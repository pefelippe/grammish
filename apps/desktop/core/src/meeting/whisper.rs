//! Runs the bundled whisper.cpp `whisper-server`: a random port on
//! 127.0.0.1, started on first use, restarted with backoff when it dies, and
//! killed with the app (the same Job Object as the model server). The app
//! runs two: a small model for live captions and a bigger one for the notes.
//!
//! whisper-server has no API key option. It listens only on 127.0.0.1, on a
//! port picked at random each start.

use super::audio::wav;
use crate::ai::AiError;
use crate::types::Lang;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct WhisperConfig {
    /// whisper-server(.exe), next to its libraries.
    pub binary: PathBuf,
    pub model: PathBuf,
    pub model_id: String,
    pub threads: usize,
    pub log_file: Option<PathBuf>,
}

const MAX_CRASHES: u32 = 5;
const LOAD_TIMEOUT: Duration = Duration::from_secs(60);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(PartialEq)]
enum State {
    Stopped,
    Starting,
    Running,
}

struct Inner {
    state: State,
    child: Option<Child>,
    port: u16,
    crashes: u32,
    next_try: Option<Instant>,
    last_error: String,
    #[cfg(windows)]
    job: Option<crate::local::server::job::Job>,
}

/// What `transcribe_detect` heard.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub text: String,
    /// The language the text came out in, when it is Portuguese or English.
    pub lang: Option<Lang>,
    /// Which of the two was likelier, when the model said.
    pub likelier: Option<Lang>,
}

impl Heard {
    pub fn from_json(v: &serde_json::Value) -> Heard {
        let code = |c: &str| match c {
            "pt" | "portuguese" => Some(Lang::PtBr),
            "en" | "english" => Some(Lang::En),
            _ => None,
        };
        let lang = v["detected_language"].as_str().or(v["language"].as_str()).and_then(code);
        let probs = &v["language_probabilities"];
        let likelier = match (probs["pt"].as_f64(), probs["en"].as_f64()) {
            (Some(pt), Some(en)) => Some(if pt >= en { Lang::PtBr } else { Lang::En }),
            _ => lang,
        };
        Heard { text: v["text"].as_str().unwrap_or_default().trim().to_string(), lang, likelier }
    }
}

pub struct WhisperServer {
    cfg: WhisperConfig,
    inner: Arc<Mutex<Inner>>,
    http: reqwest::Client,
}

impl WhisperServer {
    pub fn new(cfg: WhisperConfig) -> Self {
        let inner = Inner {
            state: State::Stopped,
            child: None,
            port: 0,
            crashes: 0,
            next_try: None,
            last_error: String::new(),
            #[cfg(windows)]
            job: None,
        };
        let http = reqwest::Client::builder().timeout(REQUEST_TIMEOUT).build().expect("http client");
        Self { cfg, inner: Arc::new(Mutex::new(inner)), http }
    }

    pub fn model_id(&self) -> &str {
        &self.cfg.model_id
    }

    pub fn is_ready(&self) -> bool {
        self.inner.lock().unwrap().state == State::Running
    }

    pub fn last_error(&self) -> String {
        self.inner.lock().unwrap().last_error.clone()
    }

    /// Starts the server in the background if it isn't running. Returns its
    /// base URL when ready, ModelLoading while it starts.
    pub fn ensure_started(&self) -> Result<String, AiError> {
        let mut g = self.inner.lock().unwrap();
        if let Some(child) = g.child.as_mut() {
            if let Ok(Some(status)) = child.try_wait() {
                g.child = None;
                g.state = State::Stopped;
                g.crashes += 1;
                g.last_error = format!("the transcription server stopped ({status})");
                g.next_try = Some(Instant::now() + backoff(g.crashes));
            }
        }
        match g.state {
            State::Running => return Ok(format!("http://127.0.0.1:{}", g.port)),
            State::Starting => return Err(AiError::ModelLoading),
            State::Stopped => {}
        }
        if g.crashes >= MAX_CRASHES {
            return Err(AiError::Unavailable(format!("the transcription server keeps stopping: {}", g.last_error)));
        }
        if g.next_try.is_some_and(|t| Instant::now() < t) {
            return Err(AiError::ModelLoading);
        }
        let port = crate::local::server::free_port().map_err(|e| AiError::Unavailable(e.to_string()))?;
        let child = self.spawn(port).map_err(|e| {
            g.last_error = e.clone();
            AiError::Unavailable(e)
        })?;
        #[cfg(windows)]
        {
            if g.job.is_none() {
                g.job = crate::local::server::job::Job::new().ok();
            }
            if let Some(j) = &g.job {
                j.assign(&child);
            }
        }
        g.child = Some(child);
        g.port = port;
        g.state = State::Starting;
        let inner = self.inner.clone();
        let http = self.http.clone();
        tokio::spawn(async move {
            let started = Instant::now();
            let url = format!("http://127.0.0.1:{port}/health");
            loop {
                tokio::time::sleep(Duration::from_millis(200)).await;
                let up = http.get(&url).timeout(Duration::from_secs(2)).send().await.is_ok_and(|r| r.status().is_success());
                let mut g = inner.lock().unwrap();
                if g.state != State::Starting {
                    return;
                }
                if up {
                    tracing::info!(ms = started.elapsed().as_millis() as u64, "transcription server ready");
                    g.state = State::Running;
                    g.crashes = 0;
                    return;
                }
                let exited = g.child.as_mut().map_or(true, |c| matches!(c.try_wait(), Ok(Some(_))));
                if exited || started.elapsed() > LOAD_TIMEOUT {
                    if let Some(mut c) = g.child.take() {
                        let _ = c.kill();
                        let _ = c.wait();
                    }
                    g.state = State::Stopped;
                    g.crashes += 1;
                    g.last_error = if exited { "the transcription server stopped while loading".into() } else { "the transcription model took too long to load".into() };
                    g.next_try = Some(Instant::now() + backoff(g.crashes));
                    return;
                }
            }
        });
        Err(AiError::ModelLoading)
    }

    fn spawn(&self, port: u16) -> Result<Child, String> {
        let c = &self.cfg;
        if !c.binary.exists() {
            return Err(format!("the transcription server isn't installed ({})", c.binary.display()));
        }
        if !c.model.exists() {
            return Err("the transcription model isn't downloaded".into());
        }
        let mut cmd = Command::new(&c.binary);
        cmd.arg("-m")
            .arg(&c.model)
            .args(["--host", "127.0.0.1", "--port", &port.to_string(), "-t", &c.threads.to_string()])
            // No fallback to higher temperatures: faster, and it makes up less.
            .args(["-nf", "-sns"])
            .stdin(Stdio::null());
        if let Some(dir) = c.binary.parent() {
            cmd.current_dir(dir); // its libraries sit next to it
            #[cfg(all(unix, not(target_os = "macos")))]
            cmd.env("LD_LIBRARY_PATH", dir);
        }
        match &c.log_file {
            Some(f) => {
                let file = std::fs::File::create(f).map_err(|e| e.to_string())?;
                cmd.stdout(Stdio::null()).stderr(file);
            }
            None => {
                cmd.stdout(Stdio::null()).stderr(Stdio::null());
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd.spawn().map_err(|e| format!("couldn't start the transcription server: {e}"))
    }

    /// Transcribes 16 kHz mono audio. `lang` is "en", "pt" or "auto";
    /// `prompt` lists words to spell right (names, the personal dictionary).
    pub async fn transcribe(&self, samples: &[f32], lang: &str, prompt: &str) -> Result<String, AiError> {
        let base = self.ensure_started()?;
        let file = reqwest::multipart::Part::bytes(wav(samples)).file_name("a.wav").mime_str("audio/wav").map_err(|e| AiError::Unavailable(e.to_string()))?;
        let mut form = reqwest::multipart::Form::new()
            .part("file", file)
            .text("response_format", "json")
            .text("temperature", "0")
            .text("language", lang.to_string());
        if !prompt.is_empty() {
            form = form.text("prompt", prompt.to_string());
        }
        let resp = self.http.post(format!("{base}/inference")).multipart(form).send().await.map_err(|e| AiError::Unavailable(e.to_string()))?;
        if !resp.status().is_success() {
            return Err(AiError::Unavailable(format!("transcription failed: HTTP {}", resp.status())));
        }
        let v: serde_json::Value = resp.json().await.map_err(|e| AiError::BadOutput(e.to_string()))?;
        if let Some(e) = v["error"].as_str() {
            return Err(AiError::BadOutput(e.into()));
        }
        Ok(v["text"].as_str().unwrap_or_default().trim().to_string())
    }

    /// Transcribes with the language left to the model, and says which it
    /// heard: the language it decoded in, and whether Portuguese or English
    /// was likelier (from its language probabilities). On a short phrase the
    /// model often decodes in some third language; the caller then asks again
    /// in the likelier of the two.
    pub async fn transcribe_detect(&self, samples: &[f32], prompt: &str) -> Result<Heard, AiError> {
        let base = self.ensure_started()?;
        let file = reqwest::multipart::Part::bytes(wav(samples)).file_name("a.wav").mime_str("audio/wav").map_err(|e| AiError::Unavailable(e.to_string()))?;
        let mut form = reqwest::multipart::Form::new()
            .part("file", file)
            .text("response_format", "verbose_json")
            .text("temperature", "0")
            .text("language", "auto");
        if !prompt.is_empty() {
            form = form.text("prompt", prompt.to_string());
        }
        let resp = self.http.post(format!("{base}/inference")).multipart(form).send().await.map_err(|e| AiError::Unavailable(e.to_string()))?;
        if !resp.status().is_success() {
            return Err(AiError::Unavailable(format!("transcription failed: HTTP {}", resp.status())));
        }
        let v: serde_json::Value = resp.json().await.map_err(|e| AiError::BadOutput(e.to_string()))?;
        if let Some(e) = v["error"].as_str() {
            return Err(AiError::BadOutput(e.into()));
        }
        Ok(Heard::from_json(&v))
    }

    pub fn stop(&self) {
        let mut g = self.inner.lock().unwrap();
        if let Some(mut c) = g.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        g.state = State::Stopped;
    }
}

impl Drop for WhisperServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn backoff(crashes: u32) -> Duration {
    Duration::from_secs(2u64.pow(crashes.min(6)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heard_picks_portuguese_or_english() {
        let v = serde_json::json!({ "text": " olá ", "detected_language": "pt", "language_probabilities": { "pt": 0.7, "en": 0.2, "ja": 0.1 } });
        assert_eq!(Heard::from_json(&v), Heard { text: "olá".into(), lang: Some(Lang::PtBr), likelier: Some(Lang::PtBr) });
        // Decoded in Japanese, but Portuguese beat English.
        let v = serde_json::json!({ "text": "こんにちは", "detected_language": "ja", "language_probabilities": { "ja": 0.5, "pt": 0.3, "en": 0.1 } });
        assert_eq!(Heard::from_json(&v), Heard { text: "こんにちは".into(), lang: None, likelier: Some(Lang::PtBr) });
    }

    #[tokio::test]
    async fn reports_a_missing_binary() {
        let s = WhisperServer::new(WhisperConfig { binary: "/nonexistent/whisper-server".into(), model: "/nonexistent/m.bin".into(), model_id: "m".into(), threads: 1, log_file: None });
        assert!(matches!(s.ensure_started(), Err(AiError::Unavailable(_))));
    }

    /// Runs the real server when GRAMMISH_TEST_WHISPER, GRAMMISH_TEST_WHISPER_MODEL
    /// and GRAMMISH_TEST_WAV (16 kHz mono 16-bit) are set, and measures one call.
    #[tokio::test]
    async fn transcribes_with_a_real_server() {
        let (Ok(bin), Ok(model), Ok(wav_path)) = (std::env::var("GRAMMISH_TEST_WHISPER"), std::env::var("GRAMMISH_TEST_WHISPER_MODEL"), std::env::var("GRAMMISH_TEST_WAV")) else { return };
        let s = WhisperServer::new(WhisperConfig { binary: bin.into(), model: model.into(), model_id: "test".into(), threads: 4, log_file: None });
        let started = Instant::now();
        while !s.is_ready() {
            let _ = s.ensure_started();
            assert!(started.elapsed() < Duration::from_secs(60), "never ready: {}", s.last_error());
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let bytes = std::fs::read(wav_path).unwrap();
        let samples: Vec<f32> = bytes[44..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
        let t = Instant::now();
        let text = s.transcribe(&samples, "auto", "").await.unwrap();
        eprintln!("{} ms: {text}", t.elapsed().as_millis());
        assert!(!text.is_empty());
    }
}
