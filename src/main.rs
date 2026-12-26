mod config;
mod discovery;
mod ftp_server;
mod http_server;
mod peers;

use config::AppConfig;
use peers::{PeerInfo, Peers};
use std::{
    fs,
    net::IpAddr,
    thread,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn main() -> Result<()> {
    let cfg = AppConfig::parse()?;
    fs::create_dir_all(&cfg.dir)?;
    let dir = cfg.dir.canonicalize()?;
    let IpAddr::V4(ip) = local_ip_address::local_ip()? else {
        return Err("IPv4 LAN required".into());
    };
    let me = PeerInfo {
        id: format!("{ip}:{}", cfg.http_port),
        name: cfg.name,
        ip,
        http_port: cfg.http_port,
        ftp_port: cfg.ftp_port,
        seen: Instant::now(),
    };
    let peers = Peers::default();
    let http = tiny_http::Server::http(("0.0.0.0", cfg.http_port))?;
    println!(
        "{} | {}\nHTTP: http://{ip}:{}/ (public, no PIN)",
        me.name,
        dir.display(),
        cfg.http_port
    );
    println!("Plaintext LAN transfer. Use only on trusted networks.");
    let registry = peers.clone();
    let root = dir.clone();
    let mut services = vec![thread::spawn(move || {
        http_server::run(http, root, registry)
    })];
    if let Some(port) = cfg.ftp_port {
        println!(
            "FTP: ftp://{ip}:{port}/ ({}, passive 50000-50050)",
            if cfg.pin.is_some() {
                "PIN"
            } else {
                "anonymous"
            }
        );
        services.push(thread::spawn(move || ftp_server::run(dir, port, cfg.pin)));
    } else {
        println!("FTP: disabled");
    }
    let registry = peers.clone();
    thread::spawn(move || {
        if let Err(e) = discovery::run(me, registry) {
            eprintln!("Discovery disabled: {e}")
        }
    });
    let mut last = None;
    loop {
        if let Some(i) = services.iter().position(thread::JoinHandle::is_finished) {
            services
                .swap_remove(i)
                .join()
                .map_err(|_| "Service panicked")??;
            return Err("Service stopped".into());
        }
        let list = peers
            .list()
            .into_iter()
            .map(|p| {
                format!(
                    "  {:?} http://{}:{}/ {}",
                    p.name,
                    p.ip,
                    p.http_port,
                    p.ftp_port
                        .map(|port| format!("ftp://{}:{port}/", p.ip))
                        .unwrap_or_default()
                )
            })
            .collect::<Vec<_>>();
        if last.as_ref() != Some(&list) {
            println!("Peers ({})\n{}", list.len(), list.join("\n"));
            last = Some(list);
        }
        thread::sleep(Duration::from_secs(1));
    }
}
