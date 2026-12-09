//! The AI side of the app: the gateway, the model on this computer (its
//! download and its server), the local store, and which engine the settings
//! pick. "On this computer" is the default; a cloud provider is used only
//! when the person picked it and added their own key.

use crate::client::Settings;
use grammish_core::ai::engines::{openai::OpenAiCompatible, remote::{Provider, Remote}, Engine, ModelSize};
use grammish_core::ai::Gateway;
use grammish_core::local::catalog::{self, ModelEntry};
use grammish_core::local::download::{self, Progress};
use grammish_core::local::server::{LocalServer, ServerConfig};
use grammish_core::store::Store;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};
use tokio_util::sync::CancellationToken;

pub const LOCAL: &str = "local";
/// Seconds without checks before the model server frees its memory.
const SLEEP_AFTER_SECS: u32 = 900;

pub struct Ai {
    pub gateway: Arc<Gateway>,
    pub store: Option<Arc<Store>>,
    models_dir: PathBuf,
    llama: PathBuf,
    log_dir: PathBuf,
    local: Mutex<Option<Arc<LocalServer>>>,
    download: Mutex<Option<(String, CancellationToken)>>,
    progress: Mutex<Progress>,
}

/// What Settings and the first-run screen show about the local model.
#[derive(Clone, Serialize)]
pub struct LocalStatus {
    pub ram_gb: u64,
    pub recommended: &'static str,
    pub selected: String,
    pub models: Vec<LocalModel>,
    pub ready: bool,
    pub error: String,
    pub downloading: Option<String>,
    pub progress: Progress,
    /// The server is found in the app's files.
    pub installed: bool,
}

#[derive(Clone, Serialize)]
pub struct LocalModel {
    #[serde(flatten)]
    pub entry: ModelEntry,
    pub downloaded: bool,
}

fn exe() -> &'static str {
    if cfg!(windows) {
        "llama-server.exe"
    } else {
        "llama-server"
    }
}

/// An OpenAI-compatible server the person runs themselves (Ollama, LM
/// Studio), used instead of the bundled one when set.
fn external_url() -> Option<String> {
    std::env::var("GRAMMISH_LOCAL_URL").ok().filter(|v| !v.trim().is_empty())
}

impl Ai {
    pub fn new(app: &AppHandle) -> Self {
        let data = app.path().app_data_dir().unwrap_or_else(|_| std::env::temp_dir().join("grammish"));
        let llama = std::env::var("GRAMMISH_LLAMA_SERVER")
            .map(PathBuf::from)
            .unwrap_or_else(|_| app.path().resource_dir().unwrap_or_default().join("llama").join(exe()));
        let store = match Store::open(&data.join("grammish.db")) {
            Ok(s) => Some(Arc::new(s)),
            Err(e) => {
                eprintln!("store: {e}");
                None
            }
        };
        let gateway = Arc::new(Gateway::new(None));
        if let Some(s) = &store {
            gateway.set_store(s.clone());
            gateway.set_words(s.words());
            gateway.set_muted(s.muted_changes());
        }
        let log_dir = app.path().app_log_dir().unwrap_or_else(|_| data.clone());
        // Dictionaries load in the background (about a tenth of a second).
        let dicts = std::env::var("GRAMMISH_DICTS").map(PathBuf::from).unwrap_or_else(|_| app.path().resource_dir().unwrap_or_default().join("dicts"));
        let g = gateway.clone();
        std::thread::spawn(move || {
            let speller = grammish_core::spell::Speller::load(&dicts);
            if speller.is_empty() {
                eprintln!("no dictionaries in {}", dicts.display());
            }
            g.set_speller(Arc::new(speller));
        });
        Self {
            gateway,
            store,
            models_dir: data.join("models"),
            llama,
            log_dir,
            local: Mutex::new(None),
            download: Mutex::new(None),
            progress: Mutex::new(Progress::default()),
        }
    }

    /// The catalog model the settings ask for, or the one that fits this computer.
    pub fn selected_model(&self, s: &Settings) -> &'static ModelEntry {
        let id = if Provider::parse(&s.provider).is_none() { s.model.as_str() } else { "" };
        catalog::by_id(id).unwrap_or_else(|| catalog::recommended(catalog::total_ram_gb()))
    }

    /// Points the gateway at the engine the settings pick, starting the
    /// local model server when it is the one.
    pub fn apply(&self, s: &Settings) {
        if s.spelling_only {
            *self.local.lock().unwrap() = None; // frees the model's memory
            self.gateway.set_engine(None);
            return;
        }
        if let Some(p) = Provider::parse(&s.provider) {
            *self.local.lock().unwrap() = None; // stops the local server
            self.gateway.set_engine(s.active_key().map(|k| Arc::new(Remote::new(p, k, &s.model)) as Arc<dyn Engine>));
            return;
        }
        if let Some(url) = external_url() {
            let model = if s.model.is_empty() { LOCAL } else { s.model.as_str() };
            self.gateway.set_engine(Some(Arc::new(OpenAiCompatible::new(LOCAL, &url, None, model, ModelSize::Small))));
            return;
        }
        let m = self.selected_model(s);
        if !download::is_present(&self.models_dir, m) {
            *self.local.lock().unwrap() = None;
            self.gateway.set_engine(None);
            return;
        }
        let mut local = self.local.lock().unwrap();
        let server = match local.as_ref() {
            Some(server) if server.model() == m.id => server.clone(),
            _ => {
                let _ = std::fs::create_dir_all(&self.log_dir);
                let server = Arc::new(LocalServer::new(ServerConfig {
                    binary: self.llama.clone(),
                    model: download::path_for(&self.models_dir, m),
                    model_id: m.id.into(),
                    threads: catalog::threads(),
                    ctx: 4096,
                    sleep_after_secs: SLEEP_AFTER_SECS,
                    log_file: Some(self.log_dir.join("llama-server.log")),
                }));
                *local = Some(server.clone());
                server
            }
        };
        self.gateway.set_engine(Some(server.clone()));
        // Load the model now, so the first check doesn't wait for it.
        tauri::async_runtime::spawn(async move {
            let _ = server.ensure_started();
        });
    }

    /// The local model is the choice but isn't downloaded yet.
    pub fn needs_model(&self, s: &Settings) -> bool {
        !s.spelling_only
            && Provider::parse(&s.provider).is_none() && external_url().is_none() && !download::is_present(&self.models_dir, self.selected_model(s))
    }

    pub fn status(&self, s: &Settings) -> LocalStatus {
        let local = self.local.lock().unwrap().clone();
        LocalStatus {
            ram_gb: catalog::total_ram_gb(),
            recommended: catalog::recommended(catalog::total_ram_gb()).id,
            selected: self.selected_model(s).id.into(),
            models: catalog::MODELS.iter().map(|m| LocalModel { entry: m.clone(), downloaded: download::is_present(&self.models_dir, m) }).collect(),
            ready: local.as_ref().is_some_and(|l| l.is_ready()) || external_url().is_some(),
            error: local.as_ref().map(|l| l.last_error()).unwrap_or_default(),
            downloading: self.download.lock().unwrap().as_ref().map(|(id, _)| id.clone()),
            progress: self.progress.lock().unwrap().clone(),
            installed: self.llama.exists() || external_url().is_some(),
        }
    }

    /// Downloads a catalog model in the background, with progress events;
    /// when done, the settings are applied again so the server starts.
    pub fn start_download(self: &Arc<Self>, app: AppHandle, id: &str) -> Result<(), String> {
        let m = catalog::by_id(id).ok_or("Unknown model.")?;
        let mut current = self.download.lock().unwrap();
        if current.is_some() {
            return Ok(());
        }
        let cancel = CancellationToken::new();
        *current = Some((m.id.into(), cancel.clone()));
        drop(current);
        let ai = self.clone();
        tauri::async_runtime::spawn(async move {
            let (tx, mut rx) = tokio::sync::watch::channel(Progress::default());
            let progress_app = app.clone();
            let progress_ai = ai.clone();
            let forward = tauri::async_runtime::spawn(async move {
                while rx.changed().await.is_ok() {
                    let p = rx.borrow().clone();
                    *progress_ai.progress.lock().unwrap() = p.clone();
                    let _ = progress_app.emit("model:progress", p);
                }
            });
            let result = download::download(m.url, m, &ai.models_dir, &tx, &cancel).await;
            drop(tx);
            let _ = forward.await;
            *ai.download.lock().unwrap() = None;
            match result {
                Ok(_) => {
                    if let Some(client) = app.try_state::<crate::client::Client>() {
                        ai.apply(&client.settings());
                    }
                    let _ = app.emit("model:progress", Progress { done: m.bytes, total: m.bytes, state: "done".into(), error: String::new() });
                }
                Err(e) if e == "cancelled" => {}
                Err(e) => {
                    let p = Progress { state: "failed".into(), error: e, ..ai.progress.lock().unwrap().clone() };
                    *ai.progress.lock().unwrap() = p.clone();
                    let _ = app.emit("model:progress", p);
                }
            }
        });
        Ok(())
    }

    pub fn cancel_download(&self) {
        if let Some((_, c)) = self.download.lock().unwrap().take() {
            c.cancel();
        }
    }

    /// Reloads the dictionary and feedback rules into the gateway.
    pub fn reload_personal(&self) {
        if let Some(s) = &self.store {
            self.gateway.set_words(s.words());
            self.gateway.set_muted(s.muted_changes());
        }
    }

    /// Apps where Grammish stays quiet.
    pub fn is_off_in(&self, app: &str) -> bool {
        self.store.as_ref().is_some_and(|s| s.apps_off().iter().any(|a| a.eq_ignore_ascii_case(app)))
    }
}

/// A cloud provider is picked but has no key yet.
pub fn needs_key(s: &Settings) -> bool {
    Provider::parse(&s.provider).is_some() && s.active_key().is_none()
}

// ---------- commands ----------

#[tauri::command]
pub fn local_status(ai: tauri::State<'_, Arc<Ai>>, client: tauri::State<'_, crate::client::Client>) -> LocalStatus {
    ai.status(&client.settings())
}

#[tauri::command]
pub fn download_model(app: AppHandle, ai: tauri::State<'_, Arc<Ai>>, id: String) -> Result<(), String> {
    ai.start_download(app, &id)
}

#[tauri::command]
pub fn cancel_download(ai: tauri::State<'_, Arc<Ai>>) {
    ai.cancel_download();
}

#[derive(Serialize)]
pub struct DebugInfo {
    engine: Option<grammish_core::ai::Status>,
    recent: Vec<grammish_core::ai::log::CallRecord>,
    summary: Vec<(String, String, i64, i64, i64)>,
    audit: Vec<grammish_core::store::AuditRow>,
    log_dir: String,
}

/// What the debug panel shows: the engine, the last calls (no text), totals.
#[tauri::command]
pub async fn debug_info(ai: tauri::State<'_, Arc<Ai>>) -> Result<DebugInfo, String> {
    let engine = ai.gateway.status().await;
    Ok(DebugInfo {
        engine,
        recent: ai.gateway.log.recent(30),
        summary: ai.store.as_ref().map(|s| s.call_summary()).unwrap_or_default(),
        audit: ai.store.as_ref().map(|s| s.recent_audit(20)).unwrap_or_default(),
        log_dir: ai.log_dir.display().to_string(),
    })
}

/// Calls and tokens per model since `since_ms` (the panel passes the start of today and of the month).
#[tauri::command]
pub fn ai_usage(ai: tauri::State<'_, Arc<Ai>>, since_ms: u64) -> Vec<grammish_core::store::UsageRow> {
    ai.store.as_ref().map(|s| s.usage_since(since_ms)).unwrap_or_default()
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// The person's dictionary and the apps Grammish is off in.
#[derive(Serialize)]
pub struct Personal {
    words: Vec<String>,
    apps_off: Vec<String>,
    muted: Vec<(String, String)>,
}

fn personal_of(ai: &Ai) -> Personal {
    let s = ai.store.as_ref();
    Personal {
        words: s.map(|s| s.words()).unwrap_or_default(),
        apps_off: s.map(|s| s.apps_off()).unwrap_or_default(),
        muted: s.map(|s| s.muted_changes()).unwrap_or_default(),
    }
}

#[tauri::command]
pub fn personal(ai: tauri::State<'_, Arc<Ai>>) -> Personal {
    personal_of(&ai)
}

/// Adds a word to the personal dictionary: never marked again.
#[tauri::command]
pub fn add_word(ai: tauri::State<'_, Arc<Ai>>, word: String) -> Result<Personal, String> {
    let store = ai.store.as_ref().ok_or("No local storage on this computer.")?;
    store.add_word(&word, now_ms());
    ai.reload_personal();
    Ok(personal_of(&ai))
}

#[tauri::command]
pub fn remove_word(ai: tauri::State<'_, Arc<Ai>>, word: String) -> Result<Personal, String> {
    let store = ai.store.as_ref().ok_or("No local storage on this computer.")?;
    store.remove_word(&word);
    ai.reload_personal();
    Ok(personal_of(&ai))
}

/// Turns Grammish off (or back on) in an app.
#[tauri::command]
pub fn set_app_off(ai: tauri::State<'_, Arc<Ai>>, app: String, off: bool) -> Result<Personal, String> {
    let store = ai.store.as_ref().ok_or("No local storage on this computer.")?;
    store.set_app_off(&app, off);
    Ok(personal_of(&ai))
}

/// Counts a dismissed suggestion; after a few, that change stops appearing.
#[tauri::command]
pub fn record_dismiss(ai: tauri::State<'_, Arc<Ai>>, original: String, replacement: String) {
    if let Some(store) = ai.store.as_ref() {
        if store.dismiss(&original, &replacement) >= grammish_core::store::DISMISS_LIMIT {
            ai.reload_personal();
        }
    }
}

/// Forgets every dismissed change.
#[tauri::command]
pub fn forget_dismissed(ai: tauri::State<'_, Arc<Ai>>) -> Personal {
    if let Some(store) = ai.store.as_ref() {
        store.forget_feedback();
        ai.reload_personal();
    }
    personal_of(&ai)
}
