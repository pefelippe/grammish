//! Downloads a model: resumable (a `.part` file and a Range request),
//! checked by SHA-256 before it is used.

use super::catalog::ModelEntry;
use futures_util::StreamExt;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Progress {
    pub done: u64,
    pub total: u64,
    /// "downloading", "verifying", "done", "failed", "cancelled".
    pub state: String,
    pub error: String,
}

pub fn path_for(dir: &Path, m: &ModelEntry) -> PathBuf {
    dir.join(m.file)
}

/// True when the model is in `dir` with the right size. The hash was
/// checked when it was downloaded.
pub fn is_present(dir: &Path, m: &ModelEntry) -> bool {
    std::fs::metadata(path_for(dir, m)).is_ok_and(|md| md.len() == m.bytes)
}

/// Downloads `m` into `dir`, continuing a partial file. Progress goes to
/// `tx`. The file gets its final name only after the hash matches.
pub async fn download(url: &str, m: &ModelEntry, dir: &Path, tx: &watch::Sender<Progress>, cancel: &CancellationToken) -> Result<PathBuf, String> {
    tokio::fs::create_dir_all(dir).await.map_err(|e| e.to_string())?;
    let target = path_for(dir, m);
    let part = dir.join(format!("{}.part", m.file));
    let mut have = tokio::fs::metadata(&part).await.map(|md| md.len()).unwrap_or(0);
    if have > m.bytes {
        let _ = tokio::fs::remove_file(&part).await;
        have = 0;
    }
    let send = |done: u64, state: &str, error: &str| {
        let _ = tx.send(Progress { done, total: m.bytes, state: state.into(), error: error.into() });
    };
    if have < m.bytes {
        send(have, "downloading", "");
        let http = reqwest::Client::builder().connect_timeout(std::time::Duration::from_secs(20)).build().map_err(|e| e.to_string())?;
        let mut req = http.get(url);
        if have > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={have}-"));
        }
        let resp = req.send().await.map_err(|e| format!("Couldn't reach the download server: {e}"))?;
        let status = resp.status().as_u16();
        if status == 200 && have > 0 {
            have = 0; // the server ignored the range: start over
        } else if status != 200 && status != 206 {
            return Err(format!("The download server answered {status}."));
        }
        let mut file = tokio::fs::OpenOptions::new().create(true).write(true).append(have > 0).truncate(have == 0).open(&part).await.map_err(|e| e.to_string())?;
        let mut stream = resp.bytes_stream();
        let mut last_sent = have;
        loop {
            let chunk = tokio::select! {
                c = stream.next() => c,
                _ = cancel.cancelled() => {
                    let _ = file.flush().await;
                    send(have, "cancelled", "");
                    return Err("cancelled".into());
                }
            };
            let Some(chunk) = chunk else { break };
            let chunk = chunk.map_err(|e| format!("The download stopped: {e}"))?;
            file.write_all(&chunk).await.map_err(|e| e.to_string())?;
            have += chunk.len() as u64;
            if have - last_sent >= 4 << 20 {
                send(have, "downloading", "");
                last_sent = have;
            }
        }
        file.flush().await.map_err(|e| e.to_string())?;
        if have != m.bytes {
            return Err(format!("The download ended early ({have} of {} bytes). Try again to continue.", m.bytes));
        }
    }
    send(have, "verifying", "");
    let hash = sha256_file(&part).await.map_err(|e| e.to_string())?;
    if hash != m.sha256 {
        let _ = tokio::fs::remove_file(&part).await;
        return Err("The downloaded file is damaged (hash mismatch). Try again.".into());
    }
    tokio::fs::rename(&part, &target).await.map_err(|e| e.to_string())?;
    send(m.bytes, "done", "");
    Ok(target)
}

pub async fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut f = tokio::fs::File::open(path).await?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncWriteExt;
    use tokio::net::TcpListener;

    /// Serves `body`, honoring a Range header, once per connection.
    async fn serve(body: Vec<u8>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let (mut s, _) = l.accept().await.unwrap();
                let body = body.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 4096];
                    let n = s.read(&mut buf).await.unwrap();
                    let req = String::from_utf8_lossy(&buf[..n]).to_lowercase();
                    let from = req.split("range: bytes=").nth(1).and_then(|r| r.split('-').next()).and_then(|v| v.trim().parse::<usize>().ok());
                    let (status, part) = match from {
                        Some(f) => ("206 Partial Content", &body[f..]),
                        None => ("200 OK", &body[..]),
                    };
                    let head = format!("HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", part.len());
                    s.write_all(head.as_bytes()).await.unwrap();
                    s.write_all(part).await.unwrap();
                });
            }
        });
        format!("http://{addr}/m.gguf")
    }

    fn entry(body: &[u8]) -> ModelEntry {
        let sha: &'static str = Box::leak(hex::encode(Sha256::digest(body)).into_boxed_str());
        ModelEntry { id: "t", name: "t", file: "t.gguf", url: "", sha256: sha, bytes: body.len() as u64, min_ram_gb: 0, license: "" }
    }

    #[tokio::test]
    async fn resumes_and_verifies() {
        let body: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let url = serve(body.clone()).await;
        let dir = std::env::temp_dir().join(format!("grammish-dl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // A partial file from an earlier attempt.
        std::fs::write(dir.join("t.gguf.part"), &body[..100_000]).unwrap();
        let m = entry(&body);
        let (tx, rx) = watch::channel(Progress::default());
        let path = download(&url, &m, &dir, &tx, &CancellationToken::new()).await.unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), body);
        assert_eq!(rx.borrow().state, "done");
        assert!(is_present(&dir, &m));

        // A wrong hash is refused and the file thrown away.
        let mut bad = entry(&body);
        bad.file = "u.gguf";
        bad.sha256 = "00";
        assert!(download(&url, &bad, &dir, &tx, &CancellationToken::new()).await.unwrap_err().contains("damaged"));
        assert!(!dir.join("u.gguf.part").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
