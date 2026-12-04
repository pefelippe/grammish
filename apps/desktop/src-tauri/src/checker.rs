//! Polls the monitor, debounces typing, calls the Grammish API and pushes the
//! results to the panel window as Tauri events.

use crate::auth::{self, Auth};
use crate::monitor::{self, FieldSnapshot};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;

const POLL_EVERY: Duration = Duration::from_millis(400);
const DEBOUNCE: Duration = Duration::from_millis(900);
const MIN_WORDS: usize = 3;

#[derive(Clone, Default)]
pub struct Paused(pub Arc<AtomicBool>);

#[derive(Clone, Serialize, Deserialize)]
pub struct Suggestion {
    pub id: u32,
    pub start: u32,
    pub end: u32,
    pub original: String,
    pub replacement: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub explanation: String,
}

#[derive(Deserialize)]
struct CheckResponse {
    suggestions: Vec<Suggestion>,
    elapsed_ms: u64,
}

#[derive(Clone, Serialize)]
struct SuggestionsEvent {
    app: String,
    text: String,
    suggestions: Vec<Suggestion>,
    elapsed_ms: u64,
}

#[derive(Clone, Serialize)]
struct StatusEvent {
    state: &'static str, // "watching" | "checking" | "error" | "unsupported" | "signed_out"
    message: String,
}

pub fn start(app: AppHandle, paused: Paused, auth: Auth) {
    let (tx, rx) = mpsc::unbounded_channel::<FieldSnapshot>();

    // UIA objects are thread-bound, so the monitor lives on its own thread.
    let status_app = app.clone();
    std::thread::spawn(move || {
        let mon = match monitor::create() {
            Ok(m) => m,
            Err(e) => {
                emit_status(&status_app, "unsupported", e);
                return;
            }
        };
        let mut last: Option<FieldSnapshot> = None;
        loop {
            std::thread::sleep(POLL_EVERY);
            if paused.0.load(Ordering::Relaxed) {
                continue;
            }
            if let Some(snap) = mon.snapshot() {
                if last.as_ref() != Some(&snap) {
                    last = Some(snap.clone());
                    if tx.send(snap).is_err() {
                        return;
                    }
                }
            }
        }
    });

    tauri::async_runtime::spawn(run_checker(app, rx, auth));
}

async fn run_checker(app: AppHandle, mut rx: mpsc::UnboundedReceiver<FieldSnapshot>, auth: Auth) {
    let url = format!("{}/v1/check", auth::api_url());
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .expect("http client");
    let mut pending: Option<FieldSnapshot> = None;
    let mut in_flight: Option<tauri::async_runtime::JoinHandle<()>> = None;
    let mut last_checked: Option<FieldSnapshot> = None;

    emit_status(&app, "watching", String::new());
    loop {
        tokio::select! {
            snap = rx.recv() => match snap {
                Some(s) => {
                    pending = Some(s);
                    // The user is still typing: an older check is now stale.
                    if let Some(h) = in_flight.take() { h.abort(); }
                }
                None => return,
            },
            _ = tokio::time::sleep(DEBOUNCE), if pending.is_some() => {
                let snap = pending.take().unwrap();
                if last_checked.as_ref() == Some(&snap) || snap.text.split_whitespace().count() < MIN_WORDS {
                    continue;
                }
                let Some(token) = auth.token() else {
                    emit_status(&app, "signed_out", String::new());
                    continue;
                };
                last_checked = Some(snap.clone());
                let (app, http, auth, url) = (app.clone(), http.clone(), auth.clone(), url.clone());
                in_flight = Some(tauri::async_runtime::spawn(async move {
                    emit_status(&app, "checking", snap.app.clone());
                    match check(&http, &url, &token, &snap).await {
                        Ok(resp) => {
                            let _ = app.emit("suggestions", SuggestionsEvent {
                                app: snap.app, text: snap.text,
                                suggestions: resp.suggestions, elapsed_ms: resp.elapsed_ms,
                            });
                            emit_status(&app, "watching", String::new());
                        }
                        Err(CheckError::Unauthorized) => {
                            auth.invalidate(&app);
                            emit_status(&app, "signed_out", String::new());
                        }
                        Err(CheckError::Other(e)) => emit_status(&app, "error", e),
                    }
                }));
            }
        }
    }
}

enum CheckError {
    Unauthorized,
    Other(String),
}

async fn check(http: &reqwest::Client, url: &str, token: &str, snap: &FieldSnapshot) -> Result<CheckResponse, CheckError> {
    let resp = http
        .post(url)
        .bearer_auth(token)
        .json(&serde_json::json!({ "text": snap.text, "app": snap.app }))
        .send()
        .await
        .map_err(|e| CheckError::Other(format!("API unreachable: {e}")))?;
    match resp.status() {
        reqwest::StatusCode::UNAUTHORIZED => return Err(CheckError::Unauthorized),
        reqwest::StatusCode::TOO_MANY_REQUESTS => return Err(CheckError::Other("too many checks, slowing down".into())),
        s if !s.is_success() => {
            let msg = resp.json::<serde_json::Value>().await.ok()
                .and_then(|v| v["error"].as_str().map(String::from))
                .unwrap_or_else(|| format!("API returned {s}"));
            return Err(CheckError::Other(msg));
        }
        _ => {}
    }
    resp.json().await.map_err(|e| CheckError::Other(format!("bad API response: {e}")))
}

fn emit_status(app: &AppHandle, state: &'static str, message: String) {
    let _ = app.emit("status", StatusEvent { state, message });
}
