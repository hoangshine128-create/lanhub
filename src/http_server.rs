use crate::peers::Peers;
use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
    thread,
};
use tempfile::NamedTempFile;
use tiny_http::{Header, Method, Request, Response, Server};

fn safe(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    !name.is_empty()
        && !name.starts_with(".lanhub-part-")
        && !name.contains("..")
        && !name.ends_with(['.', ' '])
        && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        && !name.chars().any(char::is_control)
        && !matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        && !((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4)
}

fn save(mut tmp: NamedTempFile, dir: &Path, name: &str) -> io::Result<PathBuf> {
    if !safe(name) {
        return Err(invalid());
    }
    let path = Path::new(name);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(invalid)?;
    let ext = &name[stem.len()..];
    for i in 0..10000 {
        let dest = if i == 0 {
            dir.join(name)
        } else {
            dir.join(format!("{stem} ({i}){ext}"))
        };
        match tmp.persist_noclobber(&dest) {
            Ok(_) => return Ok(dest),
            Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => tmp = e.file,
            Err(e) => return Err(e.error),
        }
    }
    Err(io::Error::other("Too many duplicate names"))
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid upload")
}

fn upload(input: impl Read, content_type: &str, dir: &Path) -> io::Result<PathBuf> {
    let mut parts = content_type.split(';');
    if !parts
        .next()
        .is_some_and(|p| p.trim().eq_ignore_ascii_case("multipart/form-data"))
    {
        return Err(invalid());
    }
    let boundary = parts
        .find_map(|p| p.trim().strip_prefix("boundary="))
        .map(|s| s.trim_matches('"'))
        .filter(|s| (1..=70).contains(&s.len()) && !s.chars().any(char::is_control))
        .ok_or_else(invalid)?;
    let mut reader = BufReader::new(input);
    let mut headers = reader.by_ref().take(16384);
    let mut line = Vec::new();
    let mut filename = None;
    for i in 0.. {
        line.clear();
        headers.read_until(b'\n', &mut line)?;
        let field = line.strip_suffix(b"\r\n").ok_or_else(invalid)?;
        if i == 0 {
            if field != format!("--{boundary}").as_bytes() {
                return Err(invalid());
            }
        } else if field.is_empty() {
            break;
        } else {
            let field = String::from_utf8_lossy(field);
            if let Some((key, value)) = field.split_once(':')
                && key.eq_ignore_ascii_case("Content-Disposition")
                && let Some((_, tail)) = value.split_once("filename=\"")
                && let Some((name, _)) = tail.split_once('"')
            {
                filename = name.rsplit(['/', '\\']).next().map(str::to_owned);
            }
        }
    }
    let name = filename.filter(|s| safe(s)).ok_or_else(invalid)?;
    let mut tmp = tempfile::Builder::new()
        .prefix(".lanhub-part-")
        .tempfile_in(dir)?;
    let marker = format!("\r\n--{boundary}");
    let find = memchr::memmem::Finder::new(marker.as_bytes());
    let mut buf = [0; 65536];
    let mut kept = 0;
    loop {
        let n = reader.read(&mut buf[kept..])?;

        let len = kept + n;
        let mut start = 0;
        while let Some(offset) = find.find(&buf[start..len]) {
            let pos = start + offset;
            let end = pos + marker.len();
            if end + 2 > len {
                break;
            }
            match &buf[end..end + 2] {
                b"--" if (n == 0 && end + 2 == len) || buf[end + 2..len].starts_with(b"\r\n") => {
                    tmp.write_all(&buf[..pos])?;
                    return save(tmp, dir, &name);
                }
                b"\r\n" => return Err(invalid()),
                _ => start = pos + 1,
            }
        }
        if n == 0 {
            return Err(invalid());
        }
        // Keep enough bytes for a delimiter split across two reads.
        let written = len.saturating_sub(marker.len() + 3);
        tmp.write_all(&buf[..written])?;
        buf.copy_within(written..len, 0);
        kept = len - written;
    }
}

fn index(dir: &Path) -> io::Result<String> {
    let mut rows = String::new();
    for entry in fs::read_dir(dir)?.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !safe(&name) || !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        let url = utf8_percent_encode(&name, NON_ALPHANUMERIC);
        let label = name
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        rows.push_str(&format!("<tr><td>{label}</td><td>{}</td><td><a href=\"/download/{url}\">Download</a></td></tr>\n",meta.len()));
    }
    Ok(include_str!("web/index.html").replace("<!--files-->", &rows))
}

fn header(key: &str, value: &str) -> io::Result<Header> {
    Header::from_bytes(key, value).map_err(|_| io::Error::other("Invalid header"))
}

fn handle(mut req: Request, dir: &Path, peers: &Peers) -> io::Result<()> {
    let url = req.url().split('?').next().unwrap_or_default();
    let response = match (req.method(), url) {
        (&Method::Get, "/") => Response::from_string(index(dir)?)
            .with_header(header("Content-Type", "text/html; charset=utf-8")?),
        (&Method::Get, "/api/peers") => {
            Response::from_string(serde_json::to_string(&peers.list())?)
                .with_header(header("Content-Type", "application/json")?)
        }
        (&Method::Get, path) if path.starts_with("/download/") => {
            if let Ok(name) = percent_decode_str(&path[10..]).decode_utf8()
                && safe(&name)
                && let path = dir.join(name.as_ref())
                && path.symlink_metadata().is_ok_and(|m| m.is_file())
                && let Ok(file) = File::open(path)
            {
                return req.respond(
                    Response::from_file(file)
                        .with_header(header("Content-Type", "application/octet-stream")?)
                        .with_header(header("Content-Disposition", "attachment")?),
                );
            }
            Response::from_string("Not found").with_status_code(404)
        }
        (&Method::Post, "/upload") => {
            let ct = req
                .headers()
                .iter()
                .find(|h| h.field.equiv("Content-Type"))
                .map(|h| h.value.to_string())
                .unwrap_or_default();
            match upload(req.as_reader(), &ct, dir) {
                Ok(_) => Response::from_string("Uploaded")
                    .with_status_code(303)
                    .with_header(header("Location", "/")?),
                Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                    Response::from_string("Invalid upload").with_status_code(400)
                }
                Err(e) => {
                    eprintln!("Upload: {e}");
                    Response::from_string("Upload failed").with_status_code(500)
                }
            }
        }
        _ => Response::from_string("Not found").with_status_code(404),
    };
    req.respond(response)
}

pub fn run(server: Server, dir: PathBuf, peers: Peers) -> crate::Result<()> {
    let server = Arc::new(server);
    thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                for req in server.incoming_requests() {
                    if let Err(e) = handle(req, &dir, &peers) {
                        eprintln!("HTTP: {e}");
                    }
                }
            });
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_traversal() {
        for path in [
            "",
            "..",
            "../secret",
            "a/b",
            r"a\b",
            "a..b",
            "C:boot",
            "NUL.txt",
            "%2e%2e%2fetc",
            "%5cwindows",
        ] {
            assert!(
                !safe(&percent_decode_str(path).decode_utf8().unwrap()),
                "{path}"
            );
        }
        assert!(safe("Tài liệu 1.zip"));
    }

    #[test]
    fn legacy_upload_and_duplicate() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut body=b"--abc\r\nContent-Disposition: form-data; name=\"file\"; filename=\"C:\\old\\game.iso\"\r\n\r\n".to_vec();
        let ct = "multipart/form-data; boundary=\"abc\"";
        let mut data = vec![0xab; 65534];
        data[..12].copy_from_slice(b"\r\n--abc--xyz");
        body.extend(&data);
        assert!(upload(&body[..], ct, dir.path()).is_err());
        assert_eq!(fs::read_dir(dir.path())?.count(), 0);
        body.extend(b"\r\n--abc--\r\n");
        let first = upload(&body[..], ct, dir.path())?;
        fs::write(&first, b"original")?;
        let second = upload(&body[..], ct, dir.path())?;
        assert_eq!(first, dir.path().join("game.iso"));
        assert_eq!(second, dir.path().join("game (1).iso"));
        assert_eq!(fs::read(first)?, b"original");
        assert_eq!(fs::read(second)?, data);
        Ok(())
    }
}
