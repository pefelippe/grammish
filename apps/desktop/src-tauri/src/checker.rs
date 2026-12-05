//! Polls the monitor, debounces typing, calls the Grammish API and pushes the
//! results to the panel window as Tauri events.

use crate::client::{ApiError, Client};
use crate::monitor::{self, FieldSnapshot};
use crate::overlay::{self, Overlay, OverlayTx};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;

const POLL_EVERY: Duration = Duration::from_millis(400);
/// The overlay follows the field and the mouse more often than the text is read.
const TICK: Duration = Duration::from_millis(80);
const DEBOUNCE: Duration = Duration::from_millis(900);
const MIN_WORDS: usize = 3;

/// Pause state: paused indefinitely, paused until a time, or running.
#[derive(Clone, Default)]
pub struct Paused(Arc<Mutex<PauseState>>);

#[derive(Default, Clone, Copy)]
struct PauseState {
    paused: bool,
    until: Option<Instant>,
    until_epoch_ms: Option<u64>,
}

#[derive(Clone, Serialize)]
pub struct PauseEvent {
    paused: bool,
    /// When a timed pause ends, in ms since the Unix epoch.
    until_ms: Option<u64>,
}

impl Paused {
    pub fn set(&self, app: &AppHandle, paused: bool, minutes: Option<u64>) {
        let mut st = self.0.lock().unwrap();
        *st = PauseState::default();
        if paused {
            st.paused = true;
            if let Some(m) = minutes {
                let d = Duration::from_secs(m * 60);
                st.until = Some(Instant::now() + d);
                st.until_epoch_ms = Some(now_ms() + d.as_millis() as u64);
            }
        }
        let ev = PauseEvent { paused: st.paused, until_ms: st.until_epoch_ms };
        drop(st);
        let _ = app.emit("pause", ev);
    }

    /// True while paused; ends an expired timed pause (and tells the UI).
    fn check(&self, app: &AppHandle) -> bool {
        let expired = {
            let st = self.0.lock().unwrap();
            if !st.paused {
                return false;
            }
            matches!(st.until, Some(t) if Instant::now() >= t)
        };
        if expired {
            self.set(app, false, None);
            return false;
        }
        true
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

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
    #[serde(default)]
    provider: String,
    #[serde(default)]
    model: String,
}

#[derive(Clone, Serialize)]
struct SuggestionsEvent {
    app: String,
    text: String,
    suggestions: Vec<Suggestion>,
    elapsed_ms: u64,
    provider: String,
    model: String,
    session: SessionStats,
}

/// Counters for the current app session, shown on the "all good" screen.
#[derive(Clone, Serialize, Default)]
struct SessionStats {
    checks: u32,
    suggestions: u32,
    apps: u32,
}

#[derive(Default)]
struct Session {
    checks: u32,
    suggestions: u32,
    apps: HashSet<String>,
}

#[derive(Clone, Serialize)]
struct StatusEvent {
    /// "watching" | "checking" | "offline" | "rate_limited" | "provider_error" | "no_key"
    /// | "error" | "unsupported" | "daily_limit"
    state: &'static str,
    message: String,
}

/// Starts the monitor thread and the checker. Returns the overlay's sender,
/// for the apply and dismiss commands.
pub fn start(app: AppHandle, paused: Paused, client: Client) -> OverlayTx {
    let (tx, rx) = mpsc::unbounded_channel::<FieldSnapshot>();
    let (overlay_tx, overlay_rx) = std::sync::mpsc::channel::<overlay::Msg>();
    let overlay_tx = OverlayTx(overlay_tx);

    // UIA objects are thread-bound, so the monitor and the overlay live on their own thread.
    let mon_app = app.clone();
    let mon_client = client.clone();
    std::thread::spawn(move || {
        let mon = match monitor::create() {
            Ok(m) => m,
            Err(e) => {
                emit_status(&mon_app, "unsupported", e);
                return;
            }
        };
        let mut overlay = Overlay::new(mon_app.clone(), overlay_rx);
        let mut last: Option<FieldSnapshot> = None;
        let mut since_read = Duration::ZERO;
        loop {
            std::thread::sleep(TICK);
            let is_paused = paused.check(&mon_app);
            overlay.tick(mon.as_ref(), !is_paused && mon_client.settings().overlay);
            since_read += TICK;
            if since_read < POLL_EVERY || is_paused {
                continue;
            }
            since_read = Duration::ZERO;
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

    tauri::async_runtime::spawn(run_checker(app, rx, client, overlay_tx.clone()));
    overlay_tx
}

async fn run_checker(app: AppHandle, mut rx: mpsc::UnboundedReceiver<FieldSnapshot>, client: Client, overlay: OverlayTx) {
    let session = Arc::new(Mutex::new(Session::default()));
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
                // Text in other languages never leaves the computer.
                let Some(language) = detect_language(&snap.text) else {
                    last_checked = Some(snap);
                    continue;
                };
                last_checked = Some(snap.clone());
                let (app, client, session, overlay) = (app.clone(), client.clone(), session.clone(), overlay.clone());
                in_flight = Some(tauri::async_runtime::spawn(async move {
                    emit_status(&app, "checking", snap.app.clone());
                    let resp: Result<CheckResponse, ApiError> =
                        client.post("/v1/check", serde_json::json!({ "text": snap.text, "app": snap.app, "language": language })).await;
                    if resp.is_err() {
                        overlay.send(overlay::Msg::Clear);
                    }
                    match resp {
                        Ok(resp) => {
                            let stats = {
                                let mut s = session.lock().unwrap();
                                s.checks += 1;
                                s.suggestions += resp.suggestions.len() as u32;
                                if !snap.app.is_empty() { s.apps.insert(snap.app.clone()); }
                                SessionStats { checks: s.checks, suggestions: s.suggestions, apps: s.apps.len() as u32 }
                            };
                            overlay.send(overlay::Msg::Show { text: snap.text.clone(), suggestions: resp.suggestions.clone() });
                            let _ = app.emit("suggestions", SuggestionsEvent {
                                app: snap.app, text: snap.text,
                                suggestions: resp.suggestions, elapsed_ms: resp.elapsed_ms,
                                provider: resp.provider, model: resp.model, session: stats,
                            });
                            emit_status(&app, "watching", String::new());
                        }
                        Err(ApiError::Offline(e)) => emit_status(&app, "offline", e),
                        Err(ApiError::RateLimited) => emit_status(&app, "rate_limited", String::new()),
                        Err(ApiError::DailyLimit(e)) => emit_status(&app, "daily_limit", e),
                        // Without a key of their own, the fix is to add one, whatever the provider said.
                        Err(ApiError::Provider(_)) if client.settings().active_key().is_none() => emit_status(&app, "no_key", String::new()),
                        Err(ApiError::Provider(e)) => emit_status(&app, "provider_error", e),
                        Err(ApiError::Other(e)) => emit_status(&app, "error", e),
                    }
                }));
            }
        }
    }
}

/// The language to check the text as: "en", "pt-BR", or "auto" when the
/// text is too short or mixed to tell. None when it is confidently another
/// language, so it is not sent at all.
fn detect_language(text: &str) -> Option<&'static str> {
    match whatlang::detect(text) {
        Some(info) if info.is_reliable() => match info.lang() {
            whatlang::Lang::Eng => Some("en"),
            whatlang::Lang::Por => Some("pt-BR"),
            _ => None,
        },
        _ => Some("auto"),
    }
}

#[cfg(test)]
mod tests {
    use super::detect_language;

    #[test]
    fn detects_language() {
        assert_eq!(detect_language("I has went to the meeting yesterday and we discussed the new budget."), Some("en"));
        assert_eq!(detect_language("Ontem eu fui na reunião e a gente discutiu o orçamento novo do projeto."), Some("pt-BR"));
        assert_eq!(detect_language("Ayer fui a la reunión y hablamos sobre el nuevo presupuesto del proyecto."), None);
        assert_eq!(detect_language("ok thx"), Some("auto"));
    }
}



fn emit_status(app: &AppHandle, state: &'static str, message: String) {
    let _ = app.emit("status", StatusEvent { state, message });
}
