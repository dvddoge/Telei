use super::*;
use crate::broadcaster::Broadcaster;

fn session() -> Arc<Live> {
    Live::new(&eframe::egui::Context::default(), vec![])
}
const SCREEN: Display = Display {
    handle: 0,
    x: 0,
    y: 0,
    w: 640,
    h: 360,
};

async fn until(check: impl Fn() -> bool) -> Result<()> {
    timeout(Duration::from_secs(8), async {
        while !check() {
            sleep(Duration::from_millis(15)).await
        }
    })
    .await?;
    Ok(())
}
async fn exercise(h: &Arc<Live>, g: &Arc<Live>) -> Result<()> {
    until(|| {
        matches!(*g.status.lock().unwrap(), Access::Allowed(_)) && h.main.video.receiver_count() > 0
    })
    .await?;

    ensure!(h.room.lock().unwrap().controller().is_none());
    let host = h.clone();
    let samples = tokio::task::spawn_blocking(move || -> Result<()> {
        let _media = Media::start()?;
        let f = Format {
            w: 640,
            h: 360,
            fps: 30,
            mbps: 4,
        };
        let mut encoder = Broadcaster::new(&host, f);
        let mut pixels = vec![0u8; 640 * 360 * 4];
        for n in 0..24u32 {
            for (j, v) in pixels.iter_mut().enumerate() {
                *v = ((j / 11) as u32 + n) as u8;
            }
            encoder.sync(&host)?;
            encoder.push(&host, &pixels, true)?;
            for k in 0..6 {
                let mut data = vec![0u8; 964];
                data[..4].copy_from_slice(&(n * 6 + k).to_le_bytes());
                let _ = host.sound.send(data.into());
            }
            std::thread::sleep(Duration::from_millis(32));
        }
        Ok(())
    });
    g.send(Command::Request);
    until(|| h.room.lock().unwrap().peers.iter().any(|p| p.request)).await?;
    let id = h
        .room
        .lock()
        .unwrap()
        .peers
        .iter()
        .find(|p| p.request)
        .unwrap()
        .id;
    h.room.lock().unwrap().decide(
        id,
        Access::Allowed(Grant {
            mouse: true,
            keys: true,
            epoch: 0,
        }),
    );
    until(|| matches!(*g.status.lock().unwrap(),Access::Allowed(v) if v.mouse && v.keys)).await?;
    let epoch = h
        .room
        .lock()
        .unwrap()
        .peers
        .iter()
        .find(|p| p.id == id)
        .unwrap()
        .rights()
        .epoch;
    h.room.lock().unwrap().device.simulate_local_input();
    until(|| matches!(*g.status.lock().unwrap(),Access::Allowed(v) if v.mouse && v.keys && v.epoch!=epoch)).await?;
    let epoch = h
        .room
        .lock()
        .unwrap()
        .peers
        .iter()
        .find(|p| p.id == id)
        .unwrap()
        .rights()
        .epoch;
    g.send(Command::Input(epoch, crate::control::Action::Reset));
    ensure!(h.room.lock().unwrap().revoke());
    until(|| matches!(*g.status.lock().unwrap(),Access::Allowed(v) if !v.any())).await?;
    samples.await??;
    until(|| g.frame.lock().unwrap().is_some() && g.audio.lock().unwrap().received()).await?;
    ensure!(g.take_frame().unwrap().size == [640, 360]);
    ensure!(g.link.lock().unwrap().contains("RTT"));
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn local_transport() -> Result<()> {
    let (h, g) = (session(), session());
    let (mut a, mut b) = (
        Wire::new(false, Trace::new("transmissor", 1)).await?,
        Wire::new(false, Trace::new("espectador", 1)).await?,
    );
    let (host_key, guest_key) = (Identity::new(), Identity::new());
    let i = host_key.invite()?;
    let parsed = Invite::parse(&i.text()?["telei1-rtc1-".len()..])?;
    let offer_desc = b.local(true).await?;
    let guest_v6 = sdp_has_ipv6(&offer_desc.sdp);
    let encrypted = guest_key.seal(i.host(), parsed, &offer_desc)?;
    ensure!(Identity::new().open(&encrypted, i).is_none());
    let mut corrupted = encrypted.clone();
    corrupted["data"] = serde_json::json!("AAAA");
    ensure!(host_key.open(&corrupted, i).is_none());
    let (from, offer) = host_key.open(&encrypted, i).context("offer")?;
    let (clean_offer, remote_cands) = strip_candidates(&offer);
    a.pc.set_remote_description(clean_offer).await?;
    let answer_desc = a.local(false).await?;
    let local_v6 = sdp_has_ipv6(&answer_desc.sdp);
    let answer = host_key.seal(from, i, &answer_desc)?;
    let (clean_answer, guest_cands) =
        strip_candidates(&guest_key.open(&answer, i).context("answer")?.1);
    b.pc.set_remote_description(clean_answer).await?;
    add_candidates_ordered(&b.pc, guest_cands, guest_v6).await;
    add_candidates_ordered(&a.pc, remote_cands, local_v6).await;
    tokio::try_join!(a.ready(), b.ready())?;
    let result = tokio::select! {
        r=media::serve(&h,&mut a,Some(SCREEN),1,short(from))=>r.context("host"),
        r=media::watch(&g,&mut b,"Teste".into())=>r.context("guest"),
        r=exercise(&h,&g)=>r.context("exercise"),
    };
    h.end();
    g.end();
    // Close both sets of channels while the SCTP association still exists.
    tokio::try_join!(
        a.ctrl.close(),
        a.video.close(),
        a.audio.close(),
        b.ctrl.close(),
        b.video.close(),
        b.audio.close()
    )?;
    tokio::try_join!(a.pc.close(), b.pc.close())?;
    result
}

#[test]
fn strip_candidates_dedups_and_orders_srflx_last() {
    let mut offer = Desc::default();
    offer.sdp = concat!(
        "v=0\r\n",
        "m=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n",
        "a=candidate:1 1 udp 100 198.51.100.1 40000 typ srflx raddr 10.0.0.2 rport 40000\r\n",
        "a=candidate:1 1 udp 100 198.51.100.1 40000 typ srflx raddr 10.0.0.2 rport 40000\r\n",
        "a=candidate:2 1 udp 200 10.0.0.2 40000 typ host\r\n",
        "a=candidate:3 1 udp 150 2001:db8::1 40001 typ srflx raddr ::1 rport 40001\r\n",
        "a=end-of-candidates\r\n",
    )
    .to_owned();
    let (clean, cands) = strip_candidates(&offer);
    assert!(!clean.sdp.contains("a=candidate:"));
    assert!(!clean.sdp.contains("a=end-of-candidates"));
    assert_eq!(cands.len(), 3);
    assert!(!cands[0].srflx && !cands[0].ipv6);
    assert!(cands[1].srflx && cands[2].srflx);
    assert!(usable_interface("Ethernet"));
    assert!(usable_interface("Wi-Fi"));
    assert!(usable_interface("Tailscale"));
    assert!(usable_interface("Radmin VPN"));
    assert!(!usable_interface("vEthernet (WSL (Hyper-V firewall))"));
    assert!(!usable_interface("VMware Network Adapter VMnet8"));
    let blocked = blocked_local_ips();
    assert!(!blocked.contains(&std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
#[ignore = "sinalização externa em canal efêmero e STUN, somente imagens sintéticas"]
async fn realtime_stun() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("telei-rtc-test-{}", std::process::id()));
    std::fs::create_dir(&dir)?;
    start_log(&dir, "test");
    let (h, g, other) = (session(), session(), session());
    let join = |viewer: Arc<Live>, name: String| async {
        until(|| !h.invite.lock().unwrap().is_empty()).await?;
        let i = Invite::parse(&h.invite.lock().unwrap()["telei1-rtc1-".len()..])?;
        guest(viewer, i, name).await
    };
    tokio::select! {
        r=host(h.clone(),Some(SCREEN))=>r.context("Supabase host"),
        r=join(g.clone(),"Teste".into())=>r.context("Supabase guest 1"),
        r=join(other.clone(),"Segundo".into())=>r.context("Supabase guest 2"),
        r=async{
            timeout(Duration::from_secs(35),async{while h.main.video.receiver_count()<2{sleep(Duration::from_millis(50)).await}}).await?;
            exercise(&h,&g).await?;
            let log = std::fs::read_to_string(dir.join("webrtc.log"))?;
            for marker in ["transmissor#", "espectador#", "local host4=", "remoto host4=", "canais=abertos", "pares="] {
                ensure!(log.contains(marker), "missing {marker}");
            }
            ensure!(!log.contains("a=candidate:") && !log.contains("telei1-") && !log.contains("sb_publishable_"));
            std::fs::remove_file(dir.join("webrtc.log"))?;
            std::fs::remove_dir(&dir)?;
            ensure!(other.take_frame().context("second viewer")?.size==[640,360]);
            ensure!(other.audio.lock().unwrap().received());
            ensure!(matches!(*other.status.lock().unwrap(),Access::Allowed(v) if !v.any()));
            Ok::<_,anyhow::Error>(())
        }=>r.context("exercise"),
    }
}
