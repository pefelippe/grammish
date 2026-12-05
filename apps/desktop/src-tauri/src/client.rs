//! Talking to the Grammish API, with no account. On first use the app
//! registers itself as an anonymous install and keeps the token in the app
//! config folder. The person's settings (tone, provider, model, own API key)
//! live in the same folder and go with each request.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// API base URL: baked in at build time (GRAMMISH_API_URL), overridable at
/// run time with the same variable, localhost by default for development.
/// An empty value counts as unset: CI defines the variable empty when the
/// repository has none, which would otherwise make every URL relative.
pub fn api_url() -> String {
    pick_api_url(std::env::var("GRAMMISH_API_URL").ok(), option_env!("GRAMMISH_API_URL"))
}

fn pick_api_url(runtime: Option<String>, baked: Option<&str>) -> String {
    let set = |v: &str| !v.trim().is_empty();
    runtime
        .filter(|v| set(v))
        .or_else(|| baked.filter(|v| set(v)).map(String::from))
        .unwrap_or_else(|| "http://localhost:8787".into())
        .trim()
        .trim_end_matches('/')
        .to_string()
}

pub const TONES: [&str; 3] = ["neutral", "formal", "casual"];

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub tone: String,
    /// "" = the service's default provider.
    pub provider: String,
    /// "" = the provider's default model.
    pub model: String,
    /// The person's own API keys, by provider. The one for `provider` is sent
    /// only to the Grammish API for the call, which passes it on unsaved.
    pub keys: BTreeMap<String, String>,
    /// Before keys were kept per provider: the one key, for `provider`. Read
    /// once and moved into `keys`; never written again.
    #[serde(skip_serializing)]
    own_key: String,
    /// Interface language: "" = follow the computer, "en" or "pt-BR".
    pub ui_language: String,
    /// Show suggestions over the text (underlines and a popover). When off,
    /// they show only in the panel, which then stays on top.
    pub overlay: bool,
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
        Self { tone: "neutral".into(), provider: String::new(), model: String::new(), keys: BTreeMap::new(), own_key: String::new(), ui_language: String::new(), overlay: true }
    }
}

/// The panel stays on top only when it is where suggestions show.
pub fn panel_on_top(app: &AppHandle, s: &Settings) {
    if let Some(panel) = app.get_webview_window("main") {
        let _ = panel.set_always_on_top(!s.overlay);
    }
}

#[derive(Serialize, Deserialize)]
struct Install {
    token: String,
}

/// Why a call failed, in terms the panel can show.
pub enum ApiError {
    Offline(String),
    RateLimited,
    DailyLimit(String),
    Provider(String),
    Other(String),
}

impl ApiError {
    pub fn message(&self) -> String {
        match self {
            ApiError::Offline(_) => format!("Cannot reach Grammish at {}. Check your connection.", api_url()),
            ApiError::RateLimited => "Too many requests. Try again in a few seconds.".into(),
            ApiError::DailyLimit(m) | ApiError::Provider(m) | ApiError::Other(m) => m.clone(),
        }
    }
}

#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    dir: Option<PathBuf>,
    token: Arc<Mutex<Option<String>>>,
    settings: Arc<Mutex<Settings>>,
}

impl Client {
    pub fn load(app: &AppHandle) -> Self {
        let dir = app.path().app_config_dir().ok();
        let read = |name: &str| dir.as_ref().and_then(|d| std::fs::read_to_string(d.join(name)).ok());
        let token = read("install.json").and_then(|s| serde_json::from_str::<Install>(&s).ok()).map(|i| i.token);
        let settings = read("settings.json").and_then(|s| serde_json::from_str::<Settings>(&s).ok()).unwrap_or_default().migrate();
        Self {
            http: reqwest::Client::builder().timeout(Duration::from_secs(60)).build().expect("http client"),
            dir,
            token: Arc::new(Mutex::new(token)),
            settings: Arc::new(Mutex::new(settings)),
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn save_settings(&self, app: &AppHandle, mut s: Settings) -> Result<Settings, String> {
        if !TONES.contains(&s.tone.as_str()) {
            return Err("Unknown tone.".into());
        }
        if !["", "en", "pt-BR"].contains(&s.ui_language.as_str()) {
            return Err("Unknown language.".into());
        }
        s.provider = s.provider.trim().to_string();
        s.model = s.model.trim().to_string();
        s.keys = s.keys.into_iter().map(|(p, k)| (p.trim().to_string(), k.trim().to_string())).filter(|(p, k)| !p.is_empty() && !k.is_empty()).collect();
        s.own_key.clear();
        if s.provider.is_empty() {
            s.model.clear(); // a model only makes sense with a provider
        }
        self.write("settings.json", &serde_json::to_string_pretty(&s).unwrap())?;
        *self.settings.lock().unwrap() = s.clone();
        let _ = app.emit("settings", &s);
        panel_on_top(app, &s);
        Ok(s)
    }

    fn write(&self, name: &str, contents: &str) -> Result<(), String> {
        let dir = self.dir.as_ref().ok_or("No settings folder on this computer.")?;
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(name), contents).map_err(|e| format!("Could not save settings: {e}"))
    }

    /// The install token, registering this copy of the app on first use.
    async fn token(&self) -> Result<String, ApiError> {
        if let Some(t) = self.token.lock().unwrap().clone() {
            return Ok(t);
        }
        let resp = self.http.post(format!("{}/v1/installs", api_url())).send().await
            .map_err(|e| ApiError::Offline(e.to_string()))?;
        if !resp.status().is_success() {
            return Err(error_from(resp).await);
        }
        let install: Install = resp.json().await.map_err(|e| ApiError::Other(format!("Bad response from Grammish: {e}")))?;
        let _ = self.write("install.json", &serde_json::to_string(&install).unwrap());
        *self.token.lock().unwrap() = Some(install.token.clone());
        Ok(install.token)
    }

    /// POSTs `body` plus the saved provider, model and tone (unless the body
    /// sets them). Registers again once if the API forgot this install.
    pub async fn post<T: for<'de> Deserialize<'de>>(&self, path: &str, mut body: serde_json::Value) -> Result<T, ApiError> {
        let s = self.settings();
        if let Some(obj) = body.as_object_mut() {
            obj.entry("tone").or_insert(s.tone.clone().into());
            obj.insert("provider".into(), s.provider.clone().into());
            obj.insert("model".into(), s.model.clone().into());
            obj.insert("explain_in".into(), ui_language(&s).into());
        }
        for attempt in 0..2 {
            let token = self.token().await?;
            let mut req = self.http.post(format!("{}{path}", api_url())).bearer_auth(token).json(&body);
            if let Some(key) = s.active_key() {
                req = req.header("X-Provider-Key", key);
            }
            let resp = req.send().await.map_err(|e| ApiError::Offline(e.to_string()))?;
            if resp.status() == reqwest::StatusCode::UNAUTHORIZED && attempt == 0 {
                *self.token.lock().unwrap() = None;
                continue;
            }
            if !resp.status().is_success() {
                return Err(error_from(resp).await);
            }
            return resp.json().await.map_err(|e| ApiError::Other(format!("Bad response from Grammish: {e}")));
        }
        Err(ApiError::Other("Grammish did not accept this install.".into()))
    }

    pub async fn providers(&self) -> Result<serde_json::Value, String> {
        let resp = self.http.get(format!("{}/v1/providers", api_url())).timeout(Duration::from_secs(10)).send().await
            .map_err(|_| ApiError::Offline(String::new()).message())?;
        if !resp.status().is_success() {
            return Err(error_from(resp).await.message());
        }
        resp.json().await.map_err(|e| format!("Bad response from Grammish: {e}"))
    }
}

async fn error_from(resp: reqwest::Response) -> ApiError {
    let status = resp.status();
    let body = resp.json::<serde_json::Value>().await.unwrap_or_default();
    let msg = body["error"].as_str().map(String::from).unwrap_or_else(|| format!("Grammish returned {status}"));
    match status.as_u16() {
        429 if body["code"] == "daily_limit" => ApiError::DailyLimit(msg),
        429 => ApiError::RateLimited,
        502 | 503 => ApiError::Provider(msg),
        _ => ApiError::Other(msg),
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

#[tauri::command]
pub async fn list_providers(client: tauri::State<'_, Client>) -> Result<serde_json::Value, String> {
    client.providers().await
}

#[derive(Serialize, Deserialize)]
pub struct Rewrite {
    rewrite: String,
    summary: String,
}

/// Rewrites the whole text in the given tone.
#[tauri::command]
pub async fn rewrite(client: tauri::State<'_, Client>, text: String, app_name: String, tone: String) -> Result<Rewrite, String> {
    client.post("/v1/rewrite", serde_json::json!({ "text": text, "app": app_name, "tone": tone })).await.map_err(|e| e.message())
}

#[cfg(test)]
mod tests {
    use super::pick_api_url;

    #[test]
    fn empty_values_count_as_unset() {
        assert_eq!(pick_api_url(None, Some("")), "http://localhost:8787");
        assert_eq!(pick_api_url(Some(" ".into()), None), "http://localhost:8787");
        assert_eq!(pick_api_url(None, Some("https://api.example.com/")), "https://api.example.com");
        assert_eq!(pick_api_url(Some("http://localhost:9000".into()), Some("https://api.example.com")), "http://localhost:9000");
    }
}
