//! Account connection. The app signs in through the browser (device code
//! flow) and keeps the session token in a file in the app config folder.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// API base URL: baked in at build time (GRAMMISH_API_URL), overridable at
/// run time with the same variable, localhost by default for development.
pub fn api_url() -> String {
    std::env::var("GRAMMISH_API_URL")
        .ok()
        .or_else(|| option_env!("GRAMMISH_API_URL").map(String::from))
        .unwrap_or_else(|| "http://localhost:8787".into())
        .trim_end_matches('/')
        .to_string()
}

#[derive(Clone, Default)]
pub struct Auth {
    inner: Arc<Mutex<Option<String>>>,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    token: String,
}

impl Auth {
    pub fn load(app: &AppHandle) -> Self {
        let token = token_path(app)
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<Stored>(&s).ok())
            .map(|s| s.token);
        Self { inner: Arc::new(Mutex::new(token)) }
    }

    pub fn token(&self) -> Option<String> {
        self.inner.lock().unwrap().clone()
    }

    fn set(&self, app: &AppHandle, token: Option<String>) {
        *self.inner.lock().unwrap() = token.clone();
        if let Some(path) = token_path(app) {
            match token {
                Some(t) => {
                    if let Some(dir) = path.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    let _ = std::fs::write(&path, serde_json::to_string(&Stored { token: t }).unwrap());
                }
                None => {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
        let _ = app.emit("auth", AccountEvent { signed_in: self.token().is_some() });
    }

    /// Called when the API rejects the token (expired or revoked).
    pub fn invalidate(&self, app: &AppHandle) {
        self.set(app, None);
    }
}

fn token_path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("session.json"))
}

#[derive(Clone, Serialize)]
struct AccountEvent {
    signed_in: bool,
}

#[derive(Serialize)]
pub struct Account {
    signed_in: bool,
    email: Option<String>,
}

#[derive(Deserialize)]
struct MeResponse {
    user: MeUser,
}

#[derive(Deserialize)]
struct MeUser {
    email: String,
}

#[tauri::command]
pub async fn get_account(app: AppHandle, auth: tauri::State<'_, Auth>) -> Result<Account, String> {
    let Some(token) = auth.token() else {
        return Ok(Account { signed_in: false, email: None });
    };
    let resp = reqwest::Client::new()
        .get(format!("{}/v1/me", api_url()))
        .bearer_auth(token)
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| format!("API unreachable: {e}"))?;
    if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
        auth.invalidate(&app);
        return Ok(Account { signed_in: false, email: None });
    }
    let me: MeResponse = resp.json().await.map_err(|e| format!("bad API response: {e}"))?;
    Ok(Account { signed_in: true, email: Some(me.user.email) })
}

#[derive(Deserialize)]
struct DeviceStart {
    device_code: String,
    user_code: String,
    verification_url: String,
    interval: u64,
    expires_in: u64,
}

#[derive(Deserialize)]
struct DeviceToken {
    status: String,
    token: Option<String>,
}

/// Starts the browser sign-in and returns the code the user should see in
/// the browser. Polling continues in the background; the "auth" event fires
/// when it succeeds, "auth_error" when it fails or expires.
#[tauri::command]
pub async fn sign_in(app: AppHandle, auth: tauri::State<'_, Auth>) -> Result<String, String> {
    let http = reqwest::Client::builder().timeout(Duration::from_secs(10)).build().map_err(|e| e.to_string())?;
    let start: DeviceStart = http
        .post(format!("{}/v1/device/start", api_url()))
        .send()
        .await
        .map_err(|e| format!("API unreachable: {e}"))?
        .json()
        .await
        .map_err(|e| format!("bad API response: {e}"))?;

    tauri_plugin_opener::open_url(&start.verification_url, None::<&str>)
        .map_err(|e| format!("could not open the browser: {e}"))?;

    let auth = auth.inner().clone();
    let user_code = start.user_code.clone();
    tauri::async_runtime::spawn(async move {
        let deadline = std::time::Instant::now() + Duration::from_secs(start.expires_in);
        while std::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_secs(start.interval.max(1))).await;
            let resp = http
                .post(format!("{}/v1/device/token", api_url()))
                .json(&serde_json::json!({ "device_code": start.device_code }))
                .send()
                .await;
            let Ok(resp) = resp else { continue }; // network blip: keep polling
            let Ok(body) = resp.json::<DeviceToken>().await else { continue };
            match body.status.as_str() {
                "approved" => {
                    auth.set(&app, body.token);
                    return;
                }
                "pending" => continue,
                _ => break,
            }
        }
        let _ = app.emit("auth_error", "Sign-in expired. Try again.");
    });
    Ok(user_code)
}

#[tauri::command]
pub async fn sign_out(app: AppHandle, auth: tauri::State<'_, Auth>) -> Result<(), String> {
    if let Some(token) = auth.token() {
        // Best effort: revoke the session on the server.
        let _ = reqwest::Client::new()
            .post(format!("{}/v1/auth/logout", api_url()))
            .bearer_auth(token)
            .timeout(Duration::from_secs(5))
            .send()
            .await;
    }
    auth.set(&app, None);
    Ok(())
}
