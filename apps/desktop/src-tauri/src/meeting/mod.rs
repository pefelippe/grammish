//! Meetings in the app: finds calls, captures both sides, shows the captions
//! window and writes the note to Obsidian when the call ends. The work itself
//! (speech detection, transcription, captions, notes) is in
//! grammish_core::meeting; this module wires it to the sound card, the
//! windows and the settings.

pub(crate) mod capture;
mod detect;
mod participants;

use crate::client::Client;
use detect::Call;
use grammish_core::local::catalog::{self, ModelEntry, WHISPER_LIVE, WHISPER_NOTES};
use grammish_core::local::download::{self, Progress};
use grammish_core::meeting::obsidian::{self, Vault};
use grammish_core::meeting::session::{self, Caption, Events, NoteTarget, Session, SessionConfig};
use grammish_core::meeting::transcript::Header;
use grammish_core::meeting::whisper::{WhisperConfig, WhisperServer};
use grammish_core::meeting::Answer;
use grammish_core::types::Lang;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tokio_util::sync::CancellationToken;

const CAPTIONS: &str = "captions";
/// Polls for a call this often.
const POLL: Duration = Duration::from_secs(2);
/// How often the people on the call are read again.
const PEOPLE_EVERY: Duration = Duration::from_secs(10);
/// A call must be seen this many polls in a row before recording starts.
const SEEN_TO_START: u32 = 2;
/// The meeting ends after the call app stops using the microphone this long.
const GONE_TO_STOP: Duration = Duration::from_secs(60);
/// Threads for the notes model: few, so the captions stay fast.
const NOTES_THREADS: usize = 2;

#[derive(Clone, Default, Serialize)]
pub struct MeetingStatus {
    pub active: bool,
    pub app: String,
    pub name: String,
    pub title: String,
    /// Epoch ms when recording started.
    pub started_at: u64,
    /// Started from the tray or the panel, not by finding a call.
    pub manual: bool,
    /// The note is being written.
    pub writing: bool,
    pub last_note: String,
    pub last_error: String,
    /// The others on the call, when the call app says (Discord for now).
    pub participants: Vec<String>,
    /// The only other person, when that is certain: their lines carry the name.
    pub other: String,
}

#[derive(Clone, Serialize)]
pub struct ModelsStatus {
    pub installed: bool,
    pub live: bool,
    pub notes: bool,
    pub downloading: bool,
    pub progress: Progress,
    pub vaults: Vec<Vault>,
    /// Where the notes go now: the vault in settings, or the one Obsidian has open.
    pub vault: Option<VaultInfo>,
}

#[derive(Clone, Debug, Serialize)]
pub struct VaultInfo {
    pub path: String,
    pub name: String,
    /// The folder is there.
    pub exists: bool,
    /// Picked by the person, not found in Obsidian's list.
    pub chosen: bool,
}

struct Active {
    session: Session,
    capture: capture::Capture,
    call: Call,
    started: Instant,
    manual: bool,
}

pub struct Meetings {
    app: AppHandle,
    dir: PathBuf,
    models_dir: PathBuf,
    log_dir: PathBuf,
    binary: PathBuf,
    live: Mutex<Option<Arc<WhisperServer>>>,
    notes: Mutex<Option<Arc<WhisperServer>>>,
    active: tokio::sync::Mutex<Option<Active>>,
    status: Mutex<MeetingStatus>,
    download: Mutex<Option<CancellationToken>>,
    progress: Mutex<Progress>,
    /// The person stopped this call by hand: don't start it again.
    dismissed: Mutex<Option<String>>,
}

fn exe() -> &'static str {
    if cfg!(windows) {
        "whisper-server.exe"
    } else {
        "whisper-server"
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Sends the session's output to the windows.
struct Emit(AppHandle);

impl Events for Emit {
    fn caption(&self, c: &Caption) {
        let _ = self.0.emit("meeting:caption", c);
    }
    fn discard(&self, id: &str) {
        let _ = self.0.emit("meeting:discard", id);
    }
    fn answer(&self, a: &Answer) {
        let _ = self.0.emit("meeting:answer", a);
    }
    fn problem(&self, message: &str) {
        let _ = self.0.emit("meeting:problem", message);
    }
}

impl Meetings {
    pub fn new(app: &AppHandle) -> Arc<Self> {
        let data = app.path().app_data_dir().unwrap_or_else(|_| std::env::temp_dir().join("grammish"));
        let binary = std::env::var("GRAMMISH_WHISPER_SERVER")
            .map(PathBuf::from)
            .unwrap_or_else(|_| app.path().resource_dir().unwrap_or_default().join("whisper").join(exe()));
        Arc::new(Self {
            app: app.clone(),
            dir: data.join("meetings"),
            models_dir: data.join("models"),
            log_dir: app.path().app_log_dir().unwrap_or_else(|_| data.clone()),
            binary,
            live: Mutex::new(None),
            notes: Mutex::new(None),
            active: tokio::sync::Mutex::new(None),
            status: Mutex::new(MeetingStatus::default()),
            download: Mutex::new(None),
            progress: Mutex::new(Progress::default()),
            dismissed: Mutex::new(None),
        })
    }

    fn client(&self) -> Client {
        self.app.state::<Client>().inner().clone()
    }

    pub fn status(&self) -> MeetingStatus {
        self.status.lock().unwrap().clone()
    }

    fn set_status(&self, f: impl FnOnce(&mut MeetingStatus)) {
        let s = {
            let mut g = self.status.lock().unwrap();
            f(&mut g);
            g.clone()
        };
        let _ = self.app.emit("meeting:status", &s);
        if let Some(tray) = self.app.tray_by_id("main") {
            let tip = if s.active { format!("Grammish · recording {}", s.name) } else { "Grammish".to_string() };
            let _ = tray.set_tooltip(Some(tip));
        }
    }

    pub fn models(&self) -> ModelsStatus {
        ModelsStatus {
            installed: self.binary.exists(),
            live: download::is_present(&self.models_dir, &WHISPER_LIVE),
            notes: download::is_present(&self.models_dir, &WHISPER_NOTES),
            downloading: self.download.lock().unwrap().is_some(),
            progress: self.progress.lock().unwrap().clone(),
            vaults: obsidian::config_path().map(|p| obsidian::vaults(&p)).unwrap_or_default(),
            vault: self.vault(&self.client()).map(|p| VaultInfo {
                name: p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.to_string_lossy().to_string()),
                exists: p.is_dir(),
                chosen: !self.client().settings().meetings.vault.trim().is_empty(),
                path: p.to_string_lossy().to_string(),
            }),
        }
    }

    fn server(&self, slot: &Mutex<Option<Arc<WhisperServer>>>, m: &ModelEntry, threads: usize) -> Option<Arc<WhisperServer>> {
        if !download::is_present(&self.models_dir, m) {
            return None;
        }
        let mut g = slot.lock().unwrap();
        if g.is_none() {
            let _ = std::fs::create_dir_all(&self.log_dir);
            *g = Some(Arc::new(WhisperServer::new(WhisperConfig {
                binary: self.binary.clone(),
                model: download::path_for(&self.models_dir, m),
                model_id: m.id.into(),
                threads,
                log_file: Some(self.log_dir.join(format!("whisper-{}.log", m.id))),
            })));
        }
        let s = g.clone();
        if let Some(s) = &s {
            let _ = s.ensure_started(); // load now, not on the first phrase
        }
        s
    }

    /// Whether a speech model is downloaded, for dictation.
    pub fn speech_ready(&self) -> bool {
        self.binary.exists() && (download::is_present(&self.models_dir, &WHISPER_NOTES) || download::is_present(&self.models_dir, &WHISPER_LIVE))
    }

    /// The speech model for dictation, loaded: the notes model, which is more
    /// accurate, else the live one. Blocks while it loads.
    pub fn dictation_server(&self) -> Option<Arc<WhisperServer>> {
        self.server(&self.notes, &WHISPER_NOTES, catalog::threads()).or_else(|| self.server(&self.live, &WHISPER_LIVE, catalog::threads()))
    }

    /// The words to spell right, for the speech model.
    pub fn vocabulary(&self) -> String {
        self.client().ai().store.as_ref().map(|st| st.words()).unwrap_or_default().join(", ").chars().take(300).collect()
    }

    /// Frees the speech models' memory after dictation, unless a call uses them.
    pub fn unload_if_idle(&self) {
        if !self.status().active {
            self.unload();
        }
    }

    /// Frees the transcription models' memory.
    fn unload(&self) {
        for slot in [&self.live, &self.notes] {
            if let Some(s) = slot.lock().unwrap().take() {
                s.stop();
            }
        }
    }

    /// The vault the notes go to: the one in settings, or the one Obsidian
    /// has open.
    fn vault(&self, client: &Client) -> Option<PathBuf> {
        let s = client.settings();
        if !s.meetings.vault.trim().is_empty() {
            return Some(PathBuf::from(s.meetings.vault.trim()));
        }
        obsidian::config_path().and_then(|p| obsidian::vaults(&p).into_iter().next()).map(|v| PathBuf::from(v.path))
    }

    pub async fn start(self: &Arc<Self>, call: Call, manual: bool) -> Result<(), String> {
        let mut active = self.active.lock().await;
        if active.is_some() {
            return Ok(());
        }
        let client = self.client();
        let s = client.settings();
        // Dictation may have loaded a model with other threads: start fresh.
        self.unload();
        let live = self.server(&self.live, &WHISPER_LIVE, catalog::threads()).ok_or("The transcription model isn't downloaded yet. Open Settings → Meetings.")?;
        let notes = self.server(&self.notes, &WHISPER_NOTES, NOTES_THREADS);
        let vocabulary: String = client.ai().store.as_ref().map(|st| st.words()).unwrap_or_default().join(", ").chars().take(300).collect();
        let started = session::local_now();
        let journal = self.dir.join(format!("{}-{}.jsonl", started.replace([':', 'T'], "-"), now_ms() % 100_000));
        let title = if call.title.is_empty() { call.name.clone() } else { call.title.clone() };
        let cfg = SessionConfig {
            journal,
            header: Header { title: title.clone(), app: call.name.clone(), started, lang: String::new() },
            live,
            notes,
            gateway: client.gateway(),
            vocabulary,
            lang: match s.meetings.language.as_str() {
                "en" => Some(Lang::En),
                "pt-BR" => Some(Lang::PtBr),
                _ => None,
            },
            hint: if crate::client::ui_language(&s) == "pt-BR" { Lang::PtBr } else { Lang::En },
            answer_lang: crate::client::ai_language(&s),
            answers: s.meetings.answers,
            web: s.meetings.web_search,
            background: s.meetings.background.clone(),
        };
        let session = Session::start(cfg, Arc::new(Emit(self.app.clone()))).map_err(|e| e.to_string())?;
        let pusher = session.pusher();
        let (tx, rx) = std::sync::mpsc::channel::<capture::Chunk>();
        std::thread::Builder::new().name("meeting-audio".into()).spawn(move || forward(rx, pusher)).map_err(|e| e.to_string())?;
        let capture = capture::Capture::start(tx);
        *active = Some(Active { session, capture, call: call.clone(), started: Instant::now(), manual });
        drop(active);
        self.set_status(|st| {
            st.active = true;
            st.app = call.app.clone();
            st.name = call.name.clone();
            st.title = title.clone();
            st.started_at = now_ms();
            st.manual = manual;
            st.last_error.clear();
        });
        show_captions(&self.app);
        Ok(())
    }

    /// Ends the meeting and writes its note.
    pub async fn stop(self: &Arc<Self>) {
        let Some(a) = self.active.lock().await.take() else { return };
        let duration = a.started.elapsed().as_millis() as u64;
        // Closing the devices joins their threads: off the async runtime.
        let capture = a.capture;
        let _ = tauri::async_runtime::spawn_blocking(move || drop(capture)).await;
        self.set_status(|st| {
            st.active = false;
            st.writing = true;
            st.participants.clear();
            st.other.clear();
        });
        hide_captions(&self.app);
        let journal = a.session.stop(duration).await;
        self.unload();
        let result = match journal {
            Ok(path) => self.write(&path).await,
            Err(e) => Err(e.to_string()),
        };
        self.set_status(|st| {
            st.writing = false;
            match result {
                Ok(Some(p)) => {
                    st.last_note = p.display().to_string();
                    st.last_error.clear();
                }
                Ok(None) => st.last_error.clear(),
                Err(e) => st.last_error = e,
            }
        });
    }

    async fn write(&self, journal: &std::path::Path) -> Result<Option<PathBuf>, String> {
        let client = self.client();
        let vault = self.vault(&client).ok_or("No Obsidian vault found. Pick its folder in Settings → Meetings.")?;
        let s = client.settings();
        let target = NoteTarget { vault, folder: s.meetings.folder.clone(), fallback_lang: if crate::client::ui_language(&s) == "pt-BR" { Lang::PtBr } else { Lang::En }, force_lang: crate::client::ai_language(&s) };
        session::write_note(journal, &client.gateway(), &target, &CancellationToken::new()).await
    }

    /// Notes of meetings that couldn't be written before (no model, a crash).
    async fn retry_pending(&self) {
        // Never the journal of the meeting being recorded.
        if self.active.lock().await.is_some() {
            return;
        }
        for journal in session::pending_journals(&self.dir) {
            if let Ok(Some(path)) = self.write(&journal).await {
                self.set_status(|st| st.last_note = path.display().to_string());
            }
        }
    }

    pub fn answer_now(&self) -> bool {
        match self.active.try_lock() {
            Ok(g) => g.as_ref().is_some_and(|a| a.session.answer_last()),
            Err(_) => false,
        }
    }

    /// Downloads both transcription models, with progress events.
    pub fn start_download(self: &Arc<Self>) {
        let cancel = {
            let mut g = self.download.lock().unwrap();
            if g.is_some() {
                return;
            }
            let c = CancellationToken::new();
            *g = Some(c.clone());
            c
        };
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut result = Ok(());
            for m in catalog::WHISPER_MODELS {
                if download::is_present(&me.models_dir, m) {
                    continue;
                }
                let (tx, mut rx) = tokio::sync::watch::channel(Progress::default());
                let fwd_me = me.clone();
                let forward = tauri::async_runtime::spawn(async move {
                    while rx.changed().await.is_ok() {
                        let p = rx.borrow().clone();
                        *fwd_me.progress.lock().unwrap() = p.clone();
                        let _ = fwd_me.app.emit("meeting:progress", p);
                    }
                });
                let r = download::download(m.url, m, &me.models_dir, &tx, &cancel).await;
                drop(tx);
                let _ = forward.await;
                if let Err(e) = r {
                    result = Err(e);
                    break;
                }
            }
            *me.download.lock().unwrap() = None;
            let p = match result {
                Ok(()) => Progress { state: "done".into(), ..Default::default() },
                Err(e) if e == "cancelled" => Progress { state: "cancelled".into(), ..Default::default() },
                Err(e) => Progress { state: "failed".into(), error: e, ..Default::default() },
            };
            *me.progress.lock().unwrap() = p.clone();
            let _ = me.app.emit("meeting:progress", p);
            // Dictation can take its shortcut now.
            crate::dictation::sync_shortcut(&me.app, me.client().settings().dictation.enabled);
        });
    }

    pub fn cancel_download(&self) {
        if let Some(c) = self.download.lock().unwrap().take() {
            c.cancel();
        }
    }

    /// Watches for calls: starts recording on one, stops when it ends, the
    /// feature is turned off, Grammish is paused or the app is turned off.
    pub fn watch(self: &Arc<Self>) {
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            me.retry_pending().await;
            let mut seen = 0u32;
            let mut gone_since: Option<Instant> = None;
            let mut last_retry = Instant::now();
            let mut people_at = Instant::now() - PEOPLE_EVERY;
            loop {
                tokio::time::sleep(POLL).await;
                let client = me.client();
                let s = client.settings();
                let paused = me.app.state::<crate::checker::Paused>().check(&me.app);
                let call = if s.meetings.enabled { tauri::async_runtime::spawn_blocking(detect::current_call).await.ok().flatten() } else { None };
                let call = call.filter(|c| !client.ai().is_off_in(&c.app));
                if call.is_none() {
                    *me.dismissed.lock().unwrap() = None;
                }
                let (active, manual, active_app) = {
                    let g = me.active.lock().await;
                    (g.is_some(), g.as_ref().is_some_and(|a| a.manual), g.as_ref().map(|a| a.call.app.clone()).unwrap_or_default())
                };
                if active && people_at.elapsed() >= PEOPLE_EVERY {
                    people_at = Instant::now();
                    let app = active_app.clone();
                    let people = tauri::async_runtime::spawn_blocking(move || participants::read(&app)).await.ok().flatten();
                    let (names, other) = match people {
                        Some(p) => {
                            let other = if p.without_me && p.others.len() == 1 { p.others[0].clone() } else { String::new() };
                            (p.others, other)
                        }
                        None => (Vec::new(), String::new()),
                    };
                    let st = me.status();
                    if st.participants != names || st.other != other {
                        me.set_status(|st| {
                            st.participants = names;
                            st.other = other;
                        });
                    }
                }
                if active {
                    let off = !s.meetings.enabled || paused || client.ai().is_off_in(&active_app);
                    let present = call.is_some() || manual;
                    let gone = if present {
                        gone_since = None;
                        false
                    } else {
                        gone_since.get_or_insert_with(Instant::now).elapsed() >= GONE_TO_STOP
                    };
                    if off || gone {
                        me.stop().await;
                        seen = 0;
                        gone_since = None;
                    }
                    continue;
                }
                gone_since = None;
                let dismissed = me.dismissed.lock().unwrap().clone();
                match call {
                    Some(c) if s.meetings.auto_start && !paused && dismissed.as_deref() != Some(c.app.as_str()) => {
                        seen += 1;
                        if seen >= SEEN_TO_START {
                            seen = 0;
                            if let Err(e) = me.start(c, false).await {
                                me.set_status(|st| st.last_error = e);
                            }
                        }
                    }
                    _ => seen = 0,
                }
                if last_retry.elapsed() > Duration::from_secs(300) {
                    last_retry = Instant::now();
                    me.retry_pending().await;
                }
            }
        });
    }

    /// The tray's start/stop: a manual meeting, or the end of the current one.
    pub async fn toggle(self: &Arc<Self>) {
        let active = self.active.lock().await.as_ref().map(|a| a.call.app.clone());
        match active {
            Some(app) => {
                *self.dismissed.lock().unwrap() = Some(app);
                self.stop().await;
            }
            None => {
                let call = tauri::async_runtime::spawn_blocking(detect::current_call).await.ok().flatten();
                let manual = call.is_none();
                let call = call.unwrap_or(Call { app: "manual".into(), name: "Meeting".into(), title: String::new() });
                if let Err(e) = self.start(call, manual).await {
                    self.set_status(|st| st.last_error = e);
                }
            }
        }
    }
}

/// Audio from the capture threads into the session, on the wall clock.
/// WASAPI loopback sends nothing while the computer is silent: the missing
/// time is filled with silence, so both sides keep the same clock and a
/// phrase from the others closes when they stop talking.
fn forward(rx: std::sync::mpsc::Receiver<capture::Chunk>, pusher: session::Pusher) {
    use grammish_core::meeting::Speaker;
    use std::sync::mpsc::RecvTimeoutError;
    const RATE: u64 = grammish_core::meeting::audio::RATE as u64;
    // Gaps shorter than this are buffering, not silence.
    const SLACK: u64 = RATE / 5;
    let start = Instant::now();
    let mut pushed = [0u64; 2];
    let sides: &[Speaker] = if cfg!(windows) { &[Speaker::Me, Speaker::Others] } else { &[Speaker::Me] };
    let slot = |s: Speaker| if s == Speaker::Me { 0 } else { 1 };
    let mut fill = |s: Speaker, incoming: u64, pushed: &mut [u64; 2]| {
        let now = (start.elapsed().as_secs_f64() * RATE as f64) as u64;
        let behind = now.saturating_sub(pushed[slot(s)] + incoming);
        if behind > SLACK {
            let zeros = (behind - SLACK / 2) as usize;
            pusher.push(s, &vec![0.0; zeros]);
            pushed[slot(s)] += zeros as u64;
        }
    };
    loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(chunk) => {
                fill(chunk.speaker, chunk.samples.len() as u64, &mut pushed);
                pusher.push(chunk.speaker, &chunk.samples);
                pushed[slot(chunk.speaker)] += chunk.samples.len() as u64;
            }
            Err(RecvTimeoutError::Timeout) => {
                for &s in sides {
                    fill(s, 0, &mut pushed);
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// The captions window: bottom center of the main screen, above other
/// windows, created the first time it is needed. With captions and answers
/// off it is only the recording bar.
fn show_captions(app: &AppHandle) {
    let m = app.state::<Client>().settings().meetings;
    let (width, height) = if m.captions || m.answers { (760.0, 300.0) } else { (420.0, 52.0) };
    let window = match app.get_webview_window(CAPTIONS) {
        Some(w) => w,
        None => {
            let built = WebviewWindowBuilder::new(app, CAPTIONS, WebviewUrl::App("index.html".into()))
                .title("Grammish captions")
                .transparent(true)
                .decorations(false)
                .shadow(false)
                .skip_taskbar(true)
                .always_on_top(true)
                .resizable(true)
                .focused(false)
                .inner_size(width, height)
                .min_inner_size(320.0, 52.0)
                .visible(false)
                .build();
            match built {
                Ok(w) => {
                    if let Ok(Some(m)) = w.primary_monitor() {
                        let (size, pos, scale) = (m.size(), m.position(), m.scale_factor());
                        let (ww, wh) = ((width * scale) as i32, (height * scale) as i32);
                        let x = pos.x + (size.width as i32 - ww) / 2;
                        let y = pos.y + size.height as i32 - wh - (70.0 * scale) as i32;
                        let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
                    }
                    w
                }
                Err(e) => {
                    eprintln!("captions window: {e}");
                    return;
                }
            }
        }
    };
    let _ = window.set_size(tauri::LogicalSize::new(width, height));
    let _ = window.show();
}

fn hide_captions(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(CAPTIONS) {
        let _ = w.hide();
    }
}

// ---------- commands ----------

#[tauri::command]
pub fn meeting_status(m: tauri::State<'_, Arc<Meetings>>) -> MeetingStatus {
    m.status()
}

#[tauri::command]
pub fn meeting_models(m: tauri::State<'_, Arc<Meetings>>) -> ModelsStatus {
    m.models()
}

#[tauri::command]
pub fn meeting_download(m: tauri::State<'_, Arc<Meetings>>) {
    m.start_download();
}

#[tauri::command]
pub fn meeting_cancel_download(m: tauri::State<'_, Arc<Meetings>>) {
    m.cancel_download();
}

#[tauri::command]
pub async fn meeting_toggle(m: tauri::State<'_, Arc<Meetings>>) -> Result<MeetingStatus, String> {
    let m = m.inner().clone();
    m.toggle().await;
    Ok(m.status())
}

#[tauri::command]
pub fn meeting_answer_now(m: tauri::State<'_, Arc<Meetings>>) -> bool {
    m.answer_now()
}

#[tauri::command]
pub fn meeting_hide_captions(app: AppHandle) {
    hide_captions(&app);
}

#[tauri::command]
pub async fn meeting_show_captions(app: AppHandle, m: tauri::State<'_, Arc<Meetings>>) -> Result<(), String> {
    if m.active.lock().await.is_some() {
        show_captions(&app);
    }
    Ok(())
}

/// `obsidian://open?path=…` for a file or a vault folder.
fn open_in_obsidian(path: &str) -> Result<(), String> {
    let encoded: String = path
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    crate::open_in_browser(&format!("obsidian://open?path={encoded}")).map_err(|e| e.to_string())
}

/// Opens a note in Obsidian: the last one written, or one in the notes folder.
#[tauri::command]
pub fn meeting_open_note(m: tauri::State<'_, Arc<Meetings>>, path: String) -> Result<(), String> {
    let client = m.client();
    let folder = client.settings().meetings.folder;
    let known = !path.is_empty() && (m.status().last_note == path || m.vault(&client).is_some_and(|v| obsidian::is_note_in(&v, &folder, std::path::Path::new(&path))));
    if !known {
        return Err("Unknown note.".into());
    }
    open_in_obsidian(&path)
}

/// The newest notes in the notes folder, for the panel.
#[tauri::command]
pub fn meeting_recent_notes(m: tauri::State<'_, Arc<Meetings>>) -> Vec<obsidian::RecentNote> {
    let client = m.client();
    let folder = client.settings().meetings.folder;
    m.vault(&client).map(|v| obsidian::recent_notes(&v, &folder, 5)).unwrap_or_default()
}

/// Asks for the vault folder. None when the person cancels.
#[tauri::command]
pub async fn meeting_pick_vault(app: AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    let mut picker = app.dialog().file();
    if let Some(home) = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }) {
        picker = picker.set_directory(home);
    }
    if let Some(panel) = app.get_webview_window("main") {
        picker = picker.set_parent(&panel);
    }
    picker.blocking_pick_folder().and_then(|f| f.into_path().ok()).map(|p| p.to_string_lossy().to_string())
}

/// Opens the vault the notes go to, in Obsidian.
#[tauri::command]
pub fn meeting_open_vault(m: tauri::State<'_, Arc<Meetings>>) -> Result<(), String> {
    let vault = m.vault(&m.client()).ok_or("No vault yet.")?;
    open_in_obsidian(&vault.to_string_lossy())
}
