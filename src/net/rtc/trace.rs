use super::*;
use std::{
    fs,
    io::Write,
    path::Path,
    sync::{OnceLock, mpsc::SyncSender},
    time::SystemTime,
};
use webrtc::{ice::candidate::CandidatePairState, stats::StatsReportType};

static LOG: OnceLock<SyncSender<String>> = OnceLock::new();

fn append(dir: &Path, line: &str) -> std::io::Result<()> {
    let file = dir.join("webrtc.log");
    if fs::metadata(&file).is_ok_and(|m| m.len() >= 256 * 1024) {
        fs::rename(&file, dir.join("webrtc-anterior.log"))?;
    }
    writeln!(
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)?,
        "{line}"
    )
}

/// Best effort only. Never block a WebRTC task on disk or on a full queue.
pub fn start_log(dir: &Path, version: &'static str) {
    let dir = dir.to_owned();
    LOG.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::sync_channel::<String>(256);
        let _ = std::thread::Builder::new()
            .name("webrtc-log".into())
            .spawn(move || {
                for line in rx {
                    let _ = append(&dir, &format!("v{version} {line}"));
                }
            });
        tx
    });
}

#[derive(Clone, Copy)]
pub(super) struct Trace {
    id: u64,
    role: &'static str,
    start: Instant,
}

impl Trace {
    pub fn new(role: &'static str, attempt: u64) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let t = Self {
            id: NEXT.fetch_add(1, Relaxed),
            role,
            start: Instant::now(),
        };
        t.write(format_args!("inicio tentativa={attempt}"));
        t
    }

    // Only static labels, counters and library enums. Never log an error string,
    // SDP, candidate address, invite, public key or signaling message.
    fn write(self, event: std::fmt::Arguments<'_>) {
        if let Some(tx) = LOG.get() {
            let ms = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            let _ = tx.try_send(format!(
                "{ms} {}#{} +{}ms {event}",
                self.role,
                self.id,
                self.start.elapsed().as_millis()
            ));
        }
    }
    pub fn event(self, label: &'static str) {
        self.write(format_args!("{label}"));
    }

    pub fn step<T, E>(
        self,
        label: &'static str,
        result: std::result::Result<T, E>,
    ) -> std::result::Result<T, E> {
        let status = if result.is_ok() { "ok" } else { "falha" };
        self.write(format_args!("{label}={status}"));
        result
    }

    pub fn candidates(self, side: &'static str, d: &Desc) {
        self.write(format_args!("{side} {}", counts(&d.sdp)));
    }

    pub fn observe(self, pc: &Pc) {
        pc.on_ice_connection_state_change(Box::new(move |s| {
            self.write(format_args!("ice={s}"));
            Box::pin(async {})
        }));
        pc.on_peer_connection_state_change(Box::new(move |s| {
            self.write(format_args!("peer={s}"));
            Box::pin(async {})
        }));
    }

    pub async fn snapshot(self, w: &Wire) {
        self.write(format_args!(
            "ice={} peer={} dtls={:?} controle={} video={} audio={}",
            w.pc.ice_connection_state(),
            w.pc.connection_state(),
            w.pc.dtls_transport().state(),
            w.ctrl.ready_state(),
            w.video.ready_state(),
            w.audio.ready_state()
        ));
        let Ok(stats) = timeout(Duration::from_millis(150), w.pc.get_stats()).await else {
            self.event("estatisticas=timeout");
            return;
        };
        let (mut total, mut ok, mut failed, mut nominated) = (0, 0, 0, 0);
        for item in stats.reports.values() {
            if let StatsReportType::CandidatePair(pair) = item {
                total += 1;
                ok += usize::from(pair.state == CandidatePairState::Succeeded);
                failed += usize::from(pair.state == CandidatePairState::Failed);
                nominated += usize::from(pair.nominated);
            }
        }
        self.write(format_args!(
            "pares={total} sucesso={ok} falha={failed} nomeados={nominated}"
        ));
    }
}

fn counts(sdp: &str) -> String {
    let mut n = [[0usize; 2]; 2];
    let mut other = 0;
    for line in sdp.lines().filter(|s| s.starts_with("a=candidate:")) {
        let mut fields = line.split_ascii_whitespace();
        let addr = fields
            .nth(4)
            .and_then(|s| s.parse::<std::net::IpAddr>().ok());
        match (addr, fields.nth(2)) {
            (Some(ip), Some("host")) => n[0][usize::from(ip.is_ipv6())] += 1,
            (Some(ip), Some("srflx")) => n[1][usize::from(ip.is_ipv6())] += 1,
            _ => other += 1,
        }
    }
    format!(
        "host4={} host6={} srflx4={} srflx6={} outros={other}",
        n[0][0], n[0][1], n[1][0], n[1][1]
    )
}

#[test]
fn only_aggregate_candidate_counts_leave_sdp() {
    let sdp = "a=ice-pwd:secret\r\na=candidate:a 1 udp 1 192.168.0.1 7777 typ host\r\na=candidate:b 1 udp 2 2001:db8::1 8888 typ srflx raddr ::1\r\na=candidate:private";
    assert_eq!(counts(sdp), "host4=1 host6=0 srflx4=0 srflx6=1 outros=1");
}

#[test]
fn log_rotates_and_preserves_last_attempt() {
    let dir = std::env::temp_dir().join(format!("telei-log-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("webrtc.log"), vec![0; 256 * 1024]).unwrap();
    append(&dir, "teste").unwrap();
    assert_eq!(
        fs::read_to_string(dir.join("webrtc.log")).unwrap().trim(),
        "teste"
    );
    for name in ["webrtc.log", "webrtc-anterior.log"] {
        fs::remove_file(dir.join(name)).unwrap();
    }
    fs::remove_dir(dir).unwrap();
}
