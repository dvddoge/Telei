use crate::{
    audio,
    capture::Display,
    codec::{Codec, Format, Kind, Media},
    control::Grant,
    session::*,
};
use anyhow::{Context, Result, anyhow, bail, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use bytes::Bytes;
use serde::{Deserialize, Serialize};
use std::{
    sync::{Arc, atomic::Ordering::*},
    time::{Duration, Instant},
};
use tokio::{
    sync::{broadcast, mpsc, watch},
    time::timeout,
};
const VIDEO_LIMIT: usize = 6 * 1024 * 1024;
mod caps {
    pub const LAYERS: u32 = 1;
    #[cfg(test)]
    pub const OPUS: u32 = 2;
    #[cfg(test)]
    pub const AV1: u32 = 4;
}

mod inbox;
pub(crate) mod ladder;
pub(crate) mod rtc;
use inbox::{Inbox, Incoming};

#[cfg(test)]
mod legacy;
#[cfg(test)]
pub(crate) use legacy::{Role, Ticket, run};

#[cfg(any(test, feature = "diagnostico-rede"))]
use iroh::{EndpointAddr, TransportAddr};
#[cfg(any(test, feature = "diagnostico-rede"))]
// Keep public candidates of both families even with many virtual adapters.
pub fn invite_addr(a: EndpointAddr) -> EndpointAddr {
    use std::net::IpAddr;
    let mut ips: Vec<_> = a
        .ip_addrs()
        .copied()
        .filter(|a| !a.ip().is_loopback())
        .collect();
    ips.sort_by_key(|a| match a.ip() {
        IpAddr::V4(ip) => {
            ip.is_private()
                || ip.is_link_local()
                || (ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1]))
        }
        IpAddr::V6(ip) => ip.is_unique_local() || ip.is_unicast_link_local(),
    });
    if let Some(first) = ips.first()
        && let Some(index) = ips.iter().position(|ip| ip.is_ipv6() != first.is_ipv6())
    {
        ips[1..=index].rotate_right(1);
    }
    let addrs = a
        .relay_urls()
        .cloned()
        .map(TransportAddr::Relay)
        .chain(ips.into_iter().map(TransportAddr::Ip))
        .take(16);
    let addr = EndpointAddr::from_parts(a.id, addrs);
    if addr.addrs.is_empty() { a } else { addr }
}

fn clear_guest(l: &Live) {
    *l.status.lock().unwrap() = Access::Pending;
    *l.audio.lock().unwrap() = Default::default();
    *l.frame.lock().unwrap() = None;
    l.stats.lock().unwrap().clear();
    l.diagnostics.reset_viewer();
    l.outbox.clear();
}

enum DecodedFrame {
    Rgba(Arc<eframe::egui::ColorImage>),
    Nv12(Arc<crate::codec::Nv12Frame>),
}

async fn show_frames(
    l: &Arc<Live>,
    inbox: Arc<Inbox>,
    host: u32,
    bytes: impl Fn() -> u64,
) -> Result<()> {
    struct Close(Arc<Inbox>);
    impl Drop for Close {
        fn drop(&mut self) {
            self.0.close();
        }
    }
    let _close = Close(inbox.clone());
    // Per-connection channel. A decoder finishing after a disconnect cannot
    // replace a new session's frame or stop the next connection.
    let (output, mut decoded) = mpsc::channel::<Result<DecodedFrame>>(1);
    let (queue, live) = (inbox.clone(), l.clone());
    spawn_media(move || {
        if let Err(e) = decode(&live, &queue, &output) {
            let _ = output.blocking_send(Err(e.context("Decodificação")));
        }
    });
    let display = async {
        let mut epoch = Instant::now();
        let mut count = 0;
        let mut received = bytes();
        while !l.done() {
            // Even static sources send a frame every second.
            let frame = timeout(Duration::from_secs(10), decoded.recv())
                .await
                .context("Sem vídeo do anfitrião")?
                .context("Decodificador encerrado")??;
            let [w, h] = match frame {
                DecodedFrame::Rgba(rgba) => {
                    let sz = rgba.size;
                    l.present(rgba);
                    sz
                }
                DecodedFrame::Nv12(nv12) => {
                    let sz = nv12.size();
                    l.present_nv12(nv12);
                    sz
                }
            };
            count += 1;
            if epoch.elapsed() >= Duration::from_secs(1) {
                let now = bytes();
                let mbps =
                    now.saturating_sub(received) as f32 * 8e-6 / epoch.elapsed().as_secs_f32();
                received = now;
                *l.stats.lock().unwrap() = format!(
                    "{w} × {h}   ·   {:.0} fps   ·   {mbps:.1} Mb/s recebidos",
                    count as f32 / epoch.elapsed().as_secs_f32()
                );
                epoch = Instant::now();
                count = 0;
            }
        }
        Ok(())
    };
    // Ask for a keyframe instead of playing seconds of old video.
    let catch_up = async {
        let mut asked = Instant::now() - Duration::from_secs(1);
        let mut before = 0;
        let mut window = Instant::now();
        while !l.done() {
            tokio::time::sleep(Duration::from_millis(50)).await;
            let count = &l.diagnostics;
            count
                .queue_ms
                .store(inbox.age().as_millis() as u32, Relaxed);
            if host & caps::LAYERS != 0
                && inbox.stale()
                && asked.elapsed() >= Duration::from_secs(1)
            {
                asked = Instant::now();
                l.outbox.push(Command::Refresh);
            }
            if window.elapsed() >= Duration::from_secs(3) {
                window = Instant::now();
                let total = count.skipped.load(Relaxed);
                let mut link = count.link.lock().unwrap();
                link.drops = (total - before) as u32;
                link.total_drops = total;
                link.queue_ms = count.queue_ms.load(Relaxed);
                before = total;
            }
        }
        Ok(())
    };
    tokio::select! {r=display=>r, r=catch_up=>r}
}

fn decode(l: &Live, inbox: &Inbox, output: &mpsc::Sender<Result<DecodedFrame>>) -> Result<()> {
    let _media = Media::start()?;
    let mut decoder: Option<(Format, Kind, Codec)> = None;
    let mut skipped = 0;
    while let Some((frame, left)) = inbox.pop() {
        let same = matches!(&decoder, Some((f, k, _)) if (*f, *k) == (frame.format, frame.kind));
        if !same {
            // A new shape or codec always starts with its own keyframe.
            if !frame.idr {
                continue;
            }
            // Release the old hardware session first.
            drop(decoder.take());
            let codec = Codec::decoder_of(frame.format, frame.kind)?;
            decoder = Some((frame.format, frame.kind, codec));
        }
        let (_, _, dec) = decoder.as_mut().unwrap();
        // Preserve predictive references, but avoid converting frames
        // that are already obsolete when the GPU is catching up.
        // Never starve display or its timeout watchdog on a slow CPU.
        let present = left < 5 || skipped >= 2;
        skipped = if present { 0 } else { skipped + 1 };
        let start = Instant::now();
        let decoded = if l.nv12_output() {
            dec.decode_nv12(&frame.data, present)?
                .map(DecodedFrame::Nv12)
        } else {
            dec.decode(&frame.data, present)?.map(DecodedFrame::Rgba)
        };
        l.diagnostics.queued.store(left as u32, Relaxed);
        if let Some(frame_out) = decoded {
            l.diagnostics.decode.record(start.elapsed());
            let mut link = l.diagnostics.link.lock().unwrap();
            link.size = (frame.format.w, frame.format.h);
            link.codec = frame.kind.name();
            link.hardware = dec.decoding_on_gpu();
            drop(link);
            if output.blocking_send(Ok(frame_out)).is_err() {
                break;
            }
        }
    }
    Ok(())
}
