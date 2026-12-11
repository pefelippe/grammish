//! The person's settings, kept on this computer (tone, provider, model, own
//! API keys), and the AI gateway built from them. No account and no Grammish
//! server: the text goes to the local model, or straight to the cloud
//! provider the person picked with their own key.

use grammish_core::ai::Gateway;
use grammish_core::types::{Lang, RewriteRequest, Tone};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};
use tokio_util::sync::CancellationToken;

pub const TONES: [&str; 3] = ["neutral", "formal", "casual"];

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub tone: String,
    /// "" or "local" = the model on this computer; else a cloud provider.
    pub provider: String,
    /// "" = the provider's default model.
    pub model: String,
    /// The person's own API keys, by provider. The one for `provider` goes
    /// only to that provider.
    pub keys: BTreeMap<String, String>,
    /// Before keys were kept per provider: the one key, for `provider`. Read
    /// once and moved into `keys`; never written again.
    #[serde(skip_serializing)]
    own_key: String,
    /// Interface language: "" = follow the computer, "en" or "pt-BR".
    pub ui_language: String,
    /// Language of what the AI writes for the person (explanations, meeting
    /// notes, suggested answers): "" = automatic, "en" or "pt-BR". Fixes and
    /// rewrites always stay in the language of the text.
    pub ai_language: String,
    /// Show suggestions over the text (underlines and a popover). When off,
    /// no fix is shown.
    pub overlay: bool,
    /// Only the dictionaries check spelling; the AI model is off and unloaded.
    pub spelling_only: bool,
    /// Install a new version as soon as the background check finds it, and
    /// restart. When off, the panel offers it and waits for a click.
    pub auto_update: bool,
    /// Start with the computer, in the tray (autostart.rs).
    pub start_with_pc: bool,
    pub meetings: MeetingSettings,
    pub dictation: DictationSettings,
}

/// Dictation (dictation.rs).
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DictationSettings {
    /// Hold Ctrl+Shift+Space to dictate. The shortcut is taken only while on.
    pub enabled: bool,
    /// "" = the language spoken, "en", "pt-BR".
    pub write_in: String,
}

impl Default for DictationSettings {
    fn default() -> Self {
        Self { enabled: true, write_in: String::new() }
    }
}

/// Meeting notes and captions (meeting/mod.rs).
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct MeetingSettings {
    /// Off until the person turns it on and has seen the notice about
    /// recording other people.
    pub enabled: bool,
    /// Start on every call found; else only from the tray or the panel.
    pub auto_start: bool,
    pub captions: bool,
    /// The Obsidian vault folder; "" = the one Obsidian has open.
    pub vault: String,
    pub folder: String,
    /// Suggest answers to questions the others ask.
    pub answers: bool,
    /// Let the answers search the web (with the person's Claude key).
    pub web_search: bool,
    /// What the person wants the answers to know: their product, clients.
    pub background: String,
    /// The language spoken: "" = Portuguese or English, found as it goes.
    pub language: String,
}

impl Default for MeetingSettings {
    fn default() -> Self {
        Self { enabled: false, auto_start: true, captions: true, vault: String::new(), folder: "Meeting Notes".into(), answers: false, web_search: false, background: String::new(), language: String::new() }
    }
}

impl Settings {
    /// The person's key for the provider in use, if they added one.
    pub fn active_key(&self) -> Option<&str> {
        self.keys.get(&self.provider).map(String::as_str).filter(|k| !k.is_empty())
    }

    /// Moves a key saved by an older version into `keys`.
    fn migrate(mut self) -> Self {
        let old = std::mem::take(&mut self.own_key);
        if !old.trim().is_empty() && !self.provider.is_empty() {
            self.keys.entry(self.provider.clone()).or_insert_with(|| old.trim().to_string());
        }
        self
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self { tone: "neutral".into(), provider: String::new(), model: String::new(), keys: BTreeMap::new(), own_key: String::new(), ui_language: String::new(), ai_language: String::new(), overlay: true, spelling_only: false, auto_update: true, start_with_pc: false, meetings: MeetingSettings::default(), dictation: DictationSettings::default() }
    }
}

#[derive(Clone)]
pub struct Client {
    dir: Option<PathBuf>,
    settings: Arc<Mutex<Settings>>,
    ai: Arc<crate::ai::Ai>,
    /// Wakes the checker to check the current text again (new key, new model).
    recheck: Arc<tokio::sync::Notify>,
}

impl Client {
    pub fn load(app: &AppHandle, ai: Arc<crate::ai::Ai>) -> Self {
        let dir = app.path().app_config_dir().ok();
        let read = |name: &str| dir.as_ref().and_then(|d| std::fs::read_to_string(d.join(name)).ok());
        let settings = read("settings.json").and_then(|s| serde_json::from_str::<Settings>(&s).ok()).unwrap_or_default().migrate();
        ai.apply(&settings);
        Self { dir, settings: Arc::new(Mutex::new(settings)), ai, recheck: Arc::new(tokio::sync::Notify::new()) }
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn gateway(&self) -> Arc<Gateway> {
        self.ai.gateway.clone()
    }

    pub fn recheck(&self) -> Arc<tokio::sync::Notify> {
        self.recheck.clone()
    }

    pub fn ai(&self) -> &crate::ai::Ai {
        &self.ai
    }

    pub fn save_settings(&self, app: &AppHandle, mut s: Settings) -> Result<Settings, String> {
        if !TONES.contains(&s.tone.as_str()) {
            return Err("Unknown tone.".into());
        }
        if [&s.ui_language, &s.ai_language, &s.dictation.write_in, &s.meetings.language].iter().any(|l| !["", "en", "pt-BR"].contains(&l.as_str())) {
            return Err("Unknown language.".into());
        }
        s.meetings.vault = s.meetings.vault.trim().to_string();
        s.meetings.folder = s.meetings.folder.trim().to_string();
        if s.meetings.folder.is_empty() {
            s.meetings.folder = MeetingSettings::default().folder;
        }
        s.provider = s.provider.trim().to_string();
        s.model = s.model.trim().to_string();
        s.keys = s.keys.into_iter().map(|(p, k)| (p.trim().to_string(), k.trim().to_string())).filter(|(p, k)| !p.is_empty() && !k.is_empty()).collect();
        s.own_key.clear();
        if s.provider == crate::ai::LOCAL {
            s.provider.clear();
        }
        self.write("settings.json", &serde_json::to_string_pretty(&s).unwrap())?;
        *self.settings.lock().unwrap() = s.clone();
        self.ai.apply(&s);
        crate::dictation::sync_shortcut(app, s.dictation.enabled);
        crate::autostart::sync(s.start_with_pc);
        let _ = app.emit("settings", &s);
        // A problem screen (no key, offline) may be fixed now: check again.
        let _ = app.emit("status", serde_json::json!({ "state": "watching", "message": "" }));
        self.recheck.notify_one();
        Ok(s)
    }

    fn write(&self, name: &str, contents: &str) -> Result<(), String> {
        let dir = self.dir.as_ref().ok_or("No settings folder on this computer.")?;
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(name), contents).map_err(|e| format!("Could not save settings: {e}"))
    }

}

/// The interface language in use: the saved choice, else the computer's.
/// Suggestions are explained in it.
pub fn ui_language(s: &Settings) -> &'static str {
    match s.ui_language.as_str() {
        "pt-BR" => "pt-BR",
        "en" => "en",
        _ => match sys_locale::get_locale() {
            Some(l) if l.to_lowercase().starts_with("pt") => "pt-BR",
            _ => "en",
        },
    }
}

/// The language the person picked for what the AI writes, if any.
pub fn ai_language(s: &Settings) -> Option<Lang> {
    match s.ai_language.as_str() {
        "en" => Some(Lang::En),
        "pt-BR" => Some(Lang::PtBr),
        _ => None,
    }
}

/// Fixes are explained in the AI language picked, else in the interface's.
pub fn explain_language(s: &Settings) -> Lang {
    ai_language(s).unwrap_or_else(|| Lang::parse(ui_language(s)))
}

// ---------- commands ----------

#[tauri::command]
pub fn get_ui_language(client: tauri::State<'_, Client>) -> &'static str {
    ui_language(&client.settings())
}

#[tauri::command]
pub fn get_settings(client: tauri::State<'_, Client>) -> Settings {
    client.settings()
}

#[tauri::command]
pub fn save_settings(app: AppHandle, client: tauri::State<'_, Client>, settings: Settings) -> Result<Settings, String> {
    client.save_settings(&app, settings)
}

/// Changes only the tone (the panel's quick switch).
#[tauri::command]
pub fn set_tone(app: AppHandle, client: tauri::State<'_, Client>, tone: String) -> Result<Settings, String> {
    let mut s = client.settings();
    s.tone = tone;
    client.save_settings(&app, s)
}

/// The providers Settings offers: this computer first, then the cloud.
#[tauri::command]
pub fn list_providers() -> serde_json::Value {
    use grammish_core::ai::engines::remote::Provider;
    let cloud = [Provider::Anthropic, Provider::OpenAi, Provider::Gemini].map(|p| serde_json::json!({ "name": p.id(), "default_model": p.default_model() }));
    let mut providers = vec![serde_json::json!({ "name": crate::ai::LOCAL, "default_model": "" })];
    providers.extend(cloud);
    serde_json::json!({ "providers": providers, "default_provider": crate::ai::LOCAL })
}

/// A rewrite, with the languages it went from and to (`to` only for a translation).
#[derive(Serialize)]
pub struct RewriteOut {
    rewrite: String,
    summary: String,
    from: &'static str,
    to: Option<&'static str>,
}

/// Rewrites the whole text in the given tone. `translate` ("auto", "en" or
/// "pt-BR") writes it in another language: "auto" picks English for a
/// Portuguese text and Portuguese for an English one.
#[tauri::command]
pub async fn rewrite(client: tauri::State<'_, Client>, text: String, app_name: String, tone: String, translate: Option<String>) -> Result<RewriteOut, String> {
    let s = client.settings();
    // A short sentence is too little for a sure answer, but the rewrite needs
    // one: sent as "auto", the model drifts into the explanation's language.
    let lang = match grammish_core::lang::detect(&text) {
        Some(Lang::Auto) => grammish_core::lang::guess(&text).unwrap_or(Lang::Auto),
        other => other.unwrap_or(Lang::Auto),
    };
    let translate_to = match translate.as_deref() {
        None | Some("") => None,
        Some("en") => Some(Lang::En),
        Some("pt-BR") => Some(Lang::PtBr),
        Some(_) => Some(if lang == Lang::En { Lang::PtBr } else { Lang::En }),
    };
    let req = RewriteRequest {
        lang,
        translate_to,
        text,
        app: app_name,
        tone: Tone::parse(&tone),
        explain_in: explain_language(&s),
    };
    let out = client.gateway().rewrite(&req, &CancellationToken::new()).await.map_err(|e| e.to_string())?;
    let from = if lang == Lang::Auto { translate_to.map_or("auto", |t| if t == Lang::En { "pt-BR" } else { "en" }) } else { lang.as_str() };
    Ok(RewriteOut { rewrite: out.rewrite, summary: out.summary, from, to: translate_to.map(|l| l.as_str()) })
}

/// Why a suggestion is right, asked for when the person opens it.
#[tauri::command]
pub async fn explain(client: tauri::State<'_, Client>, original: String, replacement: String, sentence: String) -> Result<String, String> {
    let req = grammish_core::types::ExplainRequest { original, replacement, sentence, explain_in: explain_language(&client.settings()) };
    client.gateway().explain(&req, &CancellationToken::new()).await.map_err(|e| e.to_string())
}
