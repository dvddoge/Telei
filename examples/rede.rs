//! Diagnóstico independente do Supabase. Não imprime IPs, portas nem convites.
use iroh::{Endpoint, RelayMode, Watcher, endpoint::presets};
use std::time::{Duration, Instant};
use tokio::time::{sleep, timeout};

fn main() -> std::process::ExitCode {
    use std::io::IsTerminal;
    println!("Testando UDP com os relays do Iroh. Aguarde até 20 segundos.");
    let result = if run().is_ok() {
        println!(
            "Este teste mede a rede local até os servidores. Confirme a rota entre os PCs no Telei."
        );
        std::process::ExitCode::SUCCESS
    } else {
        eprintln!("Diagnóstico inconclusivo. Confira a conexão e tente novamente.");
        std::process::ExitCode::FAILURE
    };
    if std::io::stdin().is_terminal() && !std::env::args().any(|a| a == "--sem-pausa") {
        println!("Pressione Enter para fechar.");
        let _ = std::io::stdin().read_line(&mut String::new());
    }
    result
}

#[tokio::main]
async fn run() -> anyhow::Result<()> {
    let started = Instant::now();
    let ep = Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Default)
        .bind()
        .await?;
    let mut reports = ep.net_report();
    let mut previous = None;
    for _ in 0..60 {
        let addr = ep.addr();
        let state = (
            addr.ip_addrs().filter(|a| a.is_ipv4()).count(),
            addr.ip_addrs().filter(|a| a.is_ipv6()).count(),
            addr.relay_urls().count(),
        );
        if previous != Some(state) {
            println!(
                "{} ms | candidatos IPv4 {} IPv6 {} relay {}",
                started.elapsed().as_millis(),
                state.0,
                state.1,
                state.2
            );
            previous = Some(state);
        }
        sleep(Duration::from_millis(200)).await;
    }
    let report = timeout(Duration::from_secs(6), reports.initialized()).await?;
    for (family, udp, varies) in [
        ("IPv4", report.udp_v4, report.mapping_varies_by_dest_ipv4),
        ("IPv6", report.udp_v6, report.mapping_varies_by_dest_ipv6),
    ] {
        let mapping = match varies {
            Some(true) => "varia por destino",
            Some(false) => "estável entre os destinos testados",
            None => "inconclusivo",
        };
        println!("{family} | UDP confirmado: {udp} | mapeamento: {mapping}");
    }
    let addr = ep.addr();
    for public in report
        .global_v4
        .map(std::net::SocketAddr::V4)
        .into_iter()
        .chain(report.global_v6.map(std::net::SocketAddr::V6))
    {
        let included = addr
            .ip_addrs()
            .filter(|a| !a.ip().is_loopback())
            .take(12usize.saturating_sub(addr.relay_urls().count()))
            .any(|a| *a == public);
        println!(
            "IPv{} observado no convite: {included}",
            if public.is_ipv4() { 4 } else { 6 }
        );
    }
    for (kind, relay, elapsed) in report.relay_latency.iter() {
        println!(
            "{kind:?} {relay} {} ms{}",
            elapsed.as_millis(),
            if Some(relay) == report.preferred_relay.as_ref() {
                " (preferido)"
            } else {
                ""
            }
        );
    }
    ep.close().await;
    Ok(())
}
