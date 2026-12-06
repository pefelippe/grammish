//! Polls the monitor, debounces typing, checks the text through the AI
//! gateway and pushes the results to the panel window as Tauri events.

use crate::client::Client;
use grammish_core::ai::AiError;
use grammish_core::types::{CheckRequest, Lang, Tone};
use tokio_util::sync::CancellationToken;
use crate::monitor::{self, FieldSnapshot};
use crate::overlay::{self, Overlay, OverlayTx};
use serde::Serialize;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;

const POLL_EVERY: Duration = Duration::from_millis(400);
/// The overlay follows the field and the mouse more often than the text is read.
const TICK: Duration = Duration::from_millis(80);
const DEBOUNCE: Duration = Duration::from_millis(900);
/// Below this many words only the dictionaries check the text.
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
    pub(crate) fn check(&self, app: &AppHandle) -> bool {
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

pub use grammish_core::types::Suggestion;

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
    /// "watching" | "checking" | "offline" | "loading" | "no_model" | "provider_error" | "no_key"
    /// | "error" | "unsupported"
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
    let mut latest: Option<FieldSnapshot> = None;
    let recheck = client.recheck();

    emit_status(&app, "watching", String::new());
    loop {
        tokio::select! {
            // Settings changed: the same text deserves another check.
            _ = recheck.notified() => {
                last_checked = None;
                if pending.is_none() {
                    pending = latest.clone();
                }
            },
            snap = rx.recv() => match snap {
                Some(s) => {
                    latest = Some(s.clone());
                    pending = Some(s);
                    // The user is still typing: an older check is now stale.
                    if let Some(h) = in_flight.take() { h.abort(); }
                }
                None => return,
            },
            _ = tokio::time::sleep(DEBOUNCE), if pending.is_some() => {
                let snap = pending.take().unwrap();
                let words = snap.text.split_whitespace().count();
                if last_checked.as_ref() == Some(&snap) || words == 0 {
                    continue;
                }
                // Short text gets the dictionaries only: too little for the model.
                let short = words < MIN_WORDS;
                // Text in other languages never leaves the computer. A word or
                // two is too little to tell: both dictionaries check it.
                let detected = if short { Some(Lang::Auto) } else { grammish_core::lang::detect(&snap.text) };
                let Some(language) = detected else {
                    last_checked = Some(snap);
                    continue;
                };
                last_checked = Some(snap.clone());
                let (app, client, session, overlay) = (app.clone(), client.clone(), session.clone(), overlay.clone());
                in_flight = Some(tauri::async_runtime::spawn(async move {
                    let settings = client.settings();
                    if client.ai().is_off_in(&snap.app) {
                        overlay.send(overlay::Msg::Clear);
                        return;
                    }
                    let req = CheckRequest {
                        text: snap.text.clone(),
                        app: snap.app.clone(),
                        lang: language,
                        tone: Tone::parse(&settings.tone),
                        explain_in: Lang::parse(crate::client::ui_language(&settings)),
                    };
                    let gateway = client.gateway();
                    let publish = |suggestions: Vec<Suggestion>, elapsed_ms: u64, provider: String, model: String, count: bool| {
                        let stats = {
                            let mut s = session.lock().unwrap();
                            if count {
                                s.checks += 1;
                                s.suggestions += suggestions.len() as u32;
                                if !snap.app.is_empty() { s.apps.insert(snap.app.clone()); }
                            }
                            SessionStats { checks: s.checks, suggestions: s.suggestions, apps: s.apps.len() as u32 }
                        };
                        overlay.send(overlay::Msg::Show { app: snap.app.clone(), text: snap.text.clone(), suggestions: suggestions.clone() });
                        let _ = app.emit("suggestions", SuggestionsEvent {
                            app: snap.app.clone(), text: snap.text.clone(),
                            suggestions, elapsed_ms, provider, model, session: stats,
                        });
                    };
                    // The dictionaries answer at once; the model's answer replaces theirs.
                    let started = Instant::now();
                    let spelling = gateway.spell(&req);
                    if settings.spelling_only || short {
                        publish(spelling, started.elapsed().as_millis() as u64, "spelling".into(), "hunspell".into(), true);
                        emit_status(&app, "watching", String::new());
                        return;
                    }
                    if !spelling.is_empty() {
                        publish(spelling, started.elapsed().as_millis() as u64, "spelling".into(), "hunspell".into(), false);
                    }
                    if client.ai().needs_model(&settings) {
                        emit_status(&app, "no_model", String::new());
                        return;
                    }
                    emit_status(&app, if gateway.ready() { "checking" } else { "loading" }, snap.app.clone());
                    let mut resp = gateway.check(&req, &CancellationToken::new()).await;
                    // While the model loads, try again every few seconds; new typing aborts this task.
                    let waiting = Instant::now();
                    while matches!(resp, Err(AiError::ModelLoading)) && waiting.elapsed() < Duration::from_secs(240) {
                        emit_status(&app, "loading", String::new());
                        tokio::time::sleep(Duration::from_secs(2)).await;
                        resp = gateway.check(&req, &CancellationToken::new()).await;
                    }
                    match resp {
                        Ok(resp) => {
                            publish(resp.suggestions, resp.elapsed_ms, resp.engine, resp.model, true);
                            emit_status(&app, "watching", String::new());
                        }
                        Err(AiError::Cancelled) => {}
                        Err(AiError::ModelLoading) => emit_status(&app, "loading", String::new()),
                        Err(AiError::BadKey(e)) => emit_status(&app, "no_key", e),
                        // A cloud provider picked without a key: nothing was sent.
                        Err(AiError::Unavailable(_)) if crate::ai::needs_key(&client.settings()) => emit_status(&app, "no_key", String::new()),
                        Err(e @ AiError::Unavailable(_)) => emit_status(&app, "offline", e.to_string()),
                        Err(e) => emit_status(&app, "provider_error", e.to_string()),
                    }
                }));
            }
        }
    }
}

fn emit_status(app: &AppHandle, state: &'static str, message: String) {
    let _ = app.emit("status", StatusEvent { state, message });
}
