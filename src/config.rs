use std::{env, path::PathBuf};

pub struct AppConfig {
    pub dir: PathBuf,
    pub http_port: u16,
    pub ftp_port: Option<u16>,
    pub name: String,
    pub pin: Option<String>,
}

impl AppConfig {
    pub fn parse() -> Result<Self, String> {
        let mut cfg = Self {
            dir: "shared".into(),
            http_port: 8080,
            ftp_port: Some(2121),
            name: env::var("HOSTNAME")
                .or_else(|_| env::var("COMPUTERNAME"))
                .unwrap_or_else(|_| "lanhub".into()),
            pin: None,
        };
        let mut args = env::args().skip(1);
        let mut no_ftp = false;
        while let Some(flag) = args.next() {
            let mut value = || {
                args.next()
                    .filter(|v| !v.is_empty() && !v.starts_with("--"))
                    .ok_or_else(|| format!("Missing value for {flag}"))
            };
            let mut port = || {
                value()?
                    .parse::<u16>()
                    .ok()
                    .filter(|p| *p > 0)
                    .ok_or_else(|| format!("Invalid port for {flag}"))
            };
            match flag.as_str() {
                "--dir" => cfg.dir = value()?.into(),
                "--name" => cfg.name = value()?,
                "--http-port" => cfg.http_port = port()?,
                "--ftp-port" => cfg.ftp_port = Some(port()?),
                "--no-ftp" => no_ftp = true,
                "--pin" => cfg.pin = Some(value()?),
                _ => return Err(format!("Unknown option {flag}")),
            }
        }
        if no_ftp {
            cfg.ftp_port = None;
        }
        if cfg.ftp_port == Some(cfg.http_port) {
            return Err("HTTP and FTP need different ports".into());
        }
        Ok(cfg)
    }
}
