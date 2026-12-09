//! Dictation: hold Ctrl+Shift+Space in a text field, speak, let go. The
//! microphone is recorded while the keys are down; then the speech model
//! (the one meetings use) transcribes it, the AI takes out fillers, applies
//! self-corrections and punctuates in the chosen tone, and the text is typed
//! at the caret of the field that had the focus when the keys went down.
//!
//! A small window at the bottom of the screen says what is happening. Like
//! the overlay windows it never takes focus, and is hidden off screen.

use crate::checker::Paused;
use crate::client::Client;
use crate::meeting::capture::Capture;
use crate::meeting::Meetings;
use crate::overlay::{Msg, OverlayTx};
use grammish_core::meeting::transcript::clean;
use grammish_core::types::{DictateRequest, Lang, Tone};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};
use tokio_util::sync::CancellationToken;

pub const HUD: &str = "dictation";
const OFFSCREEN: f64 = -32000.0;
/// The window, in logical pixels, and its gap above the bottom of the screen.
const HUD_W: f64 = 360.0;
const HUD_H: f64 = 64.0;
const HUD_BOTTOM: f64 = 96.0;
/// A recording ends here even if the key-up never arrives.
const MAX_RECORDING: Duration = Duration::from_secs(120);
/// Less than 0.3 s, or this quiet, is not speech: the speech model would make
/// words up from it.
const MIN_SAMPLES: usize = 16_000 * 3 / 10;
const SILENCE_RMS: f32 = 0.004;
const ERROR_SHOWS: Duration = Duration::from_secs(3);
/// The speech model's memory is freed after this long without dictation.
const UNLOAD_AFTER: Duration = Duration::from_secs(5 * 60);

pub fn shortcut() -> Shortcut {
    Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::Space)
}

struct Recording {
    capture: Capture,
    samples: Arc<Mutex<Vec<f32>>>,
    collector: std::thread::JoinHandle<()>,
    focus: Vec<i32>,
    app: String,
    id: u64,
}

#[derive(Default)]
pub struct Dictation {
    recording: Mutex<Option<Recording>>,
    /// Between the key-up and the text typed: a new press waits for it.
    busy: AtomicBool,
    /// The keys are down now. Set by the shortcut handler itself, so a press
    /// still starting knows the keys already came up.
    held: AtomicBool,
    /// Serializes press and release, which run on their own threads.
    op: Mutex<()>,
    /// Bumped by every press: stale timers (error, unload) do nothing.
    generation: AtomicU64,
}

#[derive(Clone, Serialize)]
struct HudState {
    /// "listening", "writing", "error" or "hidden".
    state: &'static str,
    /// For an error: "meeting", "no_model", "no_field", "silence",
    /// "focus_moved" or "failed".
    code: &'static str,
    message: String,
}

impl Dictation {
    /// The shortcut went down. Never blocks the caller's thread.
    pub fn pressed(self: &Arc<Self>, app: &AppHandle) {
        // Key repeats land here too: start() ignores a press while recording.
        self.held.store(true, Ordering::SeqCst);
        let (this, app) = (self.clone(), app.clone());
        std::thread::spawn(move || this.start(&app));
    }

    pub fn released(self: &Arc<Self>, app: &AppHandle) {
        self.held.store(false, Ordering::SeqCst);
        let (this, app) = (self.clone(), app.clone());
        std::thread::spawn(move || this.finish(&app));
    }

    fn start(self: &Arc<Self>, app: &AppHandle) {
        let _op = self.op.lock().unwrap();
        if self.recording.lock().unwrap().is_some() || self.busy.load(Ordering::SeqCst) {
            return;
        }
        let client = app.state::<Client>().inner().clone();
        if !client.settings().dictation.enabled || app.state::<Paused>().check(app) {
            return;
        }
        let id = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let meetings = app.state::<Arc<Meetings>>().inner().clone();
        if meetings.status().active {
            return self.fail(app, id, "meeting", "");
        }
        if !meetings.speech_ready() {
            return self.fail(app, id, "no_model", "");
        }
        // Record first: people start talking as they press.
        let (tx, rx) = mpsc::channel();
        let capture = Capture::mic(tx);
        let samples = Arc::new(Mutex::new(Vec::new()));
        let collector = {
            let samples = samples.clone();
            // Ends when the capture stops and drops its senders.
            std::thread::spawn(move || {
                for chunk in rx {
                    samples.lock().unwrap().extend_from_slice(&chunk.samples);
                }
            })
        };
        // The field that gets the text, asked of the thread that owns UI Automation.
        let (tx, rx) = mpsc::channel();
        app.state::<OverlayTx>().send(Msg::FocusId(tx));
        let Some((focus, field_app)) = rx.recv_timeout(Duration::from_millis(600)).ok().flatten() else {
            drop(capture);
            let _ = collector.join();
            return self.fail(app, id, "no_field", "");
        };
        // Load the speech model while the person speaks.
        std::thread::spawn(move || {
            meetings.dictation_server();
        });
        *self.recording.lock().unwrap() = Some(Recording { capture, samples, collector, focus, app: field_app, id });
        show(app, HudState { state: "listening", code: "", message: String::new() });

        let (this, app2) = (self.clone(), app.clone());
        std::thread::spawn(move || {
            std::thread::sleep(MAX_RECORDING);
            if this.recording.lock().unwrap().as_ref().is_some_and(|r| r.id == id) {
                // The key-up was lost: don't wait for it on the next press either.
                this.held.store(false, Ordering::SeqCst);
                this.finish(&app2);
            }
        });
        drop(_op);
        // The keys came up while this was starting.
        if !self.held.load(Ordering::SeqCst) {
            self.finish(app);
        }
    }

    fn finish(self: &Arc<Self>, app: &AppHandle) {
        let _op = self.op.lock().unwrap();
        let Some(rec) = self.recording.lock().unwrap().take() else { return };
        drop(rec.capture);
        let _ = rec.collector.join();
        let samples = std::mem::take(&mut *rec.samples.lock().unwrap());
        let (id, focus, field_app) = (rec.id, rec.focus, rec.app);
        if samples.len() < MIN_SAMPLES || rms(&samples) < SILENCE_RMS {
            return self.fail(app, id, "silence", "");
        }
        self.busy.store(true, Ordering::SeqCst);
        show(app, HudState { state: "writing", code: "", message: String::new() });
        let (this, app) = (self.clone(), app.clone());
        tauri::async_runtime::spawn(async move {
            let outcome = write(&app, samples, focus, field_app).await;
            this.busy.store(false, Ordering::SeqCst);
            match outcome {
                Ok(()) => show(&app, HudState { state: "hidden", code: "", message: String::new() }),
                Err((code, message)) => this.fail(&app, id, code, &message),
            }
            this.unload_later(&app, id);
        });
    }

    fn fail(self: &Arc<Self>, app: &AppHandle, id: u64, code: &'static str, message: &str) {
        show(app, HudState { state: "error", code, message: message.to_string() });
        let (this, app) = (self.clone(), app.clone());
        std::thread::spawn(move || {
            std::thread::sleep(ERROR_SHOWS);
            if this.generation.load(Ordering::SeqCst) == id && this.recording.lock().unwrap().is_none() && !this.busy.load(Ordering::SeqCst) {
                show(&app, HudState { state: "hidden", code: "", message: String::new() });
            }
        });
    }

    fn unload_later(self: &Arc<Self>, app: &AppHandle, id: u64) {
        let (this, app) = (self.clone(), app.clone());
        std::thread::spawn(move || {
            std::thread::sleep(UNLOAD_AFTER);
            if this.generation.load(Ordering::SeqCst) == id {
                app.state::<Arc<Meetings>>().unload_if_idle();
            }
        });
    }
}

/// Transcribes, cleans up and types. The error is a HUD code and a detail.
async fn write(app: &AppHandle, samples: Vec<f32>, focus: Vec<i32>, field_app: String) -> Result<(), (&'static str, String)> {
    let meetings = app.state::<Arc<Meetings>>().inner().clone();
    let client = app.state::<Client>().inner().clone();
    let settings = client.settings();
    let vocabulary = meetings.vocabulary();
    let server = tauri::async_runtime::spawn_blocking(move || meetings.dictation_server())
        .await
        .ok()
        .flatten()
        .ok_or(("no_model", String::new()))?;
    let heard = server.transcribe(&samples, "auto", &vocabulary).await.map_err(|e| ("failed", e.to_string()))?;
    let speech = clean(&heard).ok_or(("silence", String::new()))?;

    // Without a text model (spelling only, or none set up), the speech as heard.
    let text = if settings.spelling_only {
        speech
    } else {
        let req = DictateRequest { speech: speech.clone(), app: field_app, tone: Tone::parse(&settings.tone), write_in: write_in(&settings.dictation.write_in) };
        match client.gateway().dictate(&req, &CancellationToken::new()).await {
            Ok(t) if t.is_empty() => return Err(("silence", String::new())),
            Ok(t) => t,
            Err(e) => {
                eprintln!("dictation: {e}");
                speech
            }
        }
    };

    let (done, result) = mpsc::channel();
    app.state::<OverlayTx>().send(Msg::TypeAtCaret { focus, text, done });
    let typed = tauri::async_runtime::spawn_blocking(move || result.recv_timeout(Duration::from_secs(10)))
        .await
        .map_err(|e| ("failed", e.to_string()))?
        .map_err(|_| ("failed", "Typing took too long.".to_string()))?;
    typed.map_err(|e| if e.contains("focus moved") { ("focus_moved", String::new()) } else { ("failed", e) })
}

fn write_in(s: &str) -> Option<Lang> {
    match s {
        "en" => Some(Lang::En),
        "pt-BR" => Some(Lang::PtBr),
        _ => None,
    }
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

/// Shows the HUD at the bottom middle of the screen the mouse is on, or
/// hides it.
fn show(app: &AppHandle, state: HudState) {
    let Some(w) = app.get_webview_window(HUD) else { return };
    if state.state == "hidden" {
        let _ = w.set_position(PhysicalPosition::new(OFFSCREEN as i32, OFFSCREEN as i32));
    } else {
        let monitor = w
            .cursor_position()
            .ok()
            .and_then(|p| w.monitor_from_point(p.x, p.y).ok().flatten())
            .or_else(|| w.primary_monitor().ok().flatten());
        if let Some(m) = monitor {
            let (size, pos, scale) = (m.size(), m.position(), m.scale_factor());
            let (ww, wh) = ((HUD_W * scale) as i32, (HUD_H * scale) as i32);
            let _ = w.set_size(PhysicalSize::new(ww as u32, wh as u32));
            let x = pos.x + (size.width as i32 - ww) / 2;
            let y = pos.y + size.height as i32 - wh - (HUD_BOTTOM * scale) as i32;
            let _ = w.set_position(PhysicalPosition::new(x, y));
        }
    }
    let _ = app.emit_to(HUD, "dictation:state", state);
}

pub fn create_window(app: &AppHandle) -> tauri::Result<()> {
    let w = WebviewWindowBuilder::new(app, HUD, WebviewUrl::App("index.html".into()))
        .title("Grammish")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .resizable(false)
        .focusable(false)
        .focused(false)
        .visible(true)
        .position(OFFSCREEN, OFFSCREEN)
        .inner_size(HUD_W, HUD_H)
        .build()?;
    w.set_ignore_cursor_events(true)?;
    Ok(())
}

/// Takes the shortcut only while dictation is on and can work (Windows, a
/// speech model downloaded), so it stays free for other apps otherwise.
pub fn sync_shortcut(app: &AppHandle, enabled: bool) {
    let ready = app.try_state::<Arc<Meetings>>().is_some_and(|m| m.speech_ready());
    let want = cfg!(windows) && enabled && ready;
    let gs = app.global_shortcut();
    let sc = shortcut();
    let on = gs.is_registered(sc);
    let result = match (want, on) {
        (true, false) => gs.register(sc),
        (false, true) => gs.unregister(sc),
        _ => Ok(()),
    };
    if let Err(e) = result {
        eprintln!("dictation shortcut: {e}");
    }
}
