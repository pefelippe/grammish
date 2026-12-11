//! Interface updates without a new installer.
//!
//! The interface (HTML, JS, CSS, fonts) is built into the app, but a newer
//! one can be published on its own: `.github/workflows/release-ui.yml` packs
//! the built `dist/` into one JSON file, signs it with the updater's key and
//! uploads it to the `ui` release. The app looks for it at start and every
//! few hours, while automatic updates are on, and takes it only when:
//!
//! - the signature checks out with the updater's public key, since the
//!   interface can call every command (API keys included), and
//! - it was built for this exact app version: the workflow publishes only
//!   when the Rust side is unchanged since that version's release, so the
//!   interface never calls a command this app doesn't have.
//!
//! The package is kept in the app data folder and checked again at every
//! start. Any file it doesn't hold, or a package that fails a check, falls
//! back to the interface built in.

use base64::Engine;
use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tauri::utils::assets::{AssetKey, AssetsIter, CspHash};
use tauri::{AppHandle, Assets, Manager, Runtime};

const BASE: &str = "https://github.com/pefelippe/grammish/releases/download/ui";
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// A package as published: the app version it is for, the commit it was
/// built from, and every file of `dist/`, by served path ("/index.html").
#[derive(Deserialize)]
struct Package {
    app: String,
    build: String,
    files: HashMap<String, String>,
}

/// The small unsigned file next to the package: only says whether a
/// download is worth it. The package itself is what gets checked.
#[derive(Deserialize)]
struct Meta {
    app: String,
    build: String,
}

/// The interface in use, when a published one replaced the built-in one.
#[derive(Default)]
struct Loaded {
    build: String,
    files: HashMap<String, Vec<u8>>,
}

/// Shared between the asset provider and the update check.
#[derive(Clone)]
pub struct UiUpdates {
    loaded: Arc<RwLock<Option<Arc<Loaded>>>>,
    version: String,
    pubkey: String,
    dir: Option<PathBuf>,
}

impl UiUpdates {
    /// Reads the package saved by an earlier check, if it is still good for
    /// this version. Call before the app starts, so the first window gets it.
    pub fn load<R: Runtime>(context: &tauri::Context<R>) -> Self {
        let config = context.config();
        let pubkey = config.plugins.0.get("updater").and_then(|u| u.get("pubkey")).and_then(|k| k.as_str()).unwrap_or_default().to_string();
        let version = config.version.clone().unwrap_or_default();
        let dir = dirs::data_dir().map(|d| d.join(&config.identifier).join("ui"));
        let ui = Self { loaded: Arc::default(), version, pubkey, dir };
        if let Some(dir) = &ui.dir {
            match (std::fs::read(dir.join("ui.json")), std::fs::read_to_string(dir.join("ui.json.sig"))) {
                (Ok(data), Ok(sig)) => match ui.open(&data, &sig) {
                    Ok(loaded) => *ui.loaded.write().unwrap() = Some(Arc::new(loaded)),
                    // Built for another version, or damaged: drop it.
                    Err(e) => {
                        eprintln!("saved interface package not used: {e}");
                        let _ = std::fs::remove_dir_all(dir);
                    }
                },
                _ => {}
            }
        }
        ui
    }

    /// The commit the interface in use was built from; None for the built-in one.
    pub fn build(&self) -> Option<String> {
        self.loaded.read().unwrap().as_ref().map(|l| l.build.clone())
    }

    /// The built-in assets, served unless the loaded package has the file.
    pub fn assets<R: Runtime>(&self, embedded: Box<dyn Assets<R>>) -> Box<dyn Assets<R>> {
        Box::new(UiAssets { embedded, loaded: self.loaded.clone() })
    }

    /// Checks the signature and the version, then decodes the files.
    fn open(&self, data: &[u8], sig: &str) -> Result<Loaded, String> {
        verify(data, sig, &self.pubkey)?;
        let package: Package = serde_json::from_slice(data).map_err(|e| e.to_string())?;
        if package.app != self.version {
            return Err(format!("built for {}, this is {}", package.app, self.version));
        }
        if !package.files.contains_key("/index.html") {
            return Err("no index.html".into());
        }
        let b64 = base64::engine::general_purpose::STANDARD;
        let files = package.files.into_iter().map(|(path, body)| b64.decode(body).map(|bytes| (path, bytes))).collect::<Result<_, _>>().map_err(|e| e.to_string())?;
        Ok(Loaded { build: package.build, files })
    }

    /// Looks for a newer interface at start and every few hours, while
    /// automatic updates are on.
    pub fn watch(&self, app: &AppHandle) {
        let ui = self.clone();
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let http = reqwest::Client::builder().timeout(Duration::from_secs(60)).build().unwrap_or_default();
            loop {
                if app.state::<crate::client::Client>().settings().auto_update {
                    match ui.fetch(&http).await {
                        Ok(true) => reload_if_hidden(&app),
                        Ok(false) => {}
                        Err(e) => eprintln!("interface update check: {e}"),
                    }
                }
                tokio::time::sleep(EVERY).await;
            }
        });
    }

    /// Downloads, checks and saves a newer package. True when one was taken.
    async fn fetch(&self, http: &reqwest::Client) -> Result<bool, String> {
        let get = |name: &str| http.get(format!("{BASE}/{name}")).send();
        let meta = get("ui-meta.json").await.map_err(|e| e.to_string())?;
        if !meta.status().is_success() {
            return Ok(false); // nothing published yet
        }
        let meta: Meta = meta.json().await.map_err(|e| e.to_string())?;
        if meta.app != self.version || self.build().as_deref() == Some(meta.build.as_str()) {
            return Ok(false);
        }
        let data = get("ui.json").await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?.bytes().await.map_err(|e| e.to_string())?;
        let sig = get("ui.json.sig").await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?.text().await.map_err(|e| e.to_string())?;
        let loaded = self.open(&data, &sig)?;
        if let Some(dir) = &self.dir {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            std::fs::write(dir.join("ui.json"), &data).map_err(|e| e.to_string())?;
            std::fs::write(dir.join("ui.json.sig"), &sig).map_err(|e| e.to_string())?;
        }
        eprintln!("interface updated to {}", loaded.build);
        *self.loaded.write().unwrap() = Some(Arc::new(loaded));
        Ok(true)
    }
}

/// The panel takes the new interface at once when nobody is looking at it.
/// The windows over other apps take it at the next start.
fn reload_if_hidden(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if !w.is_visible().unwrap_or(true) {
            let _ = w.eval("location.reload()");
        }
    }
}

/// Same check as the app updater: a minisign signature, base64-encoded, by
/// the key whose public half is in tauri.conf.json.
fn verify(data: &[u8], sig: &str, pubkey: &str) -> Result<(), String> {
    let b64 = base64::engine::general_purpose::STANDARD;
    let text = |s: &str| b64.decode(s.trim()).ok().and_then(|b| String::from_utf8(b).ok()).ok_or_else(|| "not base64".to_string());
    let key = PublicKey::decode(&text(pubkey)?).map_err(|e| e.to_string())?;
    let sig = Signature::decode(&text(sig)?).map_err(|e| e.to_string())?;
    key.verify(data, &sig, true).map_err(|e| format!("bad signature: {e}"))
}

struct UiAssets<R: Runtime> {
    embedded: Box<dyn Assets<R>>,
    loaded: Arc<RwLock<Option<Arc<Loaded>>>>,
}

impl<R: Runtime> Assets<R> for UiAssets<R> {
    fn get(&self, key: &AssetKey) -> Option<Cow<'_, [u8]>> {
        let loaded = self.loaded.read().unwrap().clone();
        if let Some(bytes) = loaded.as_ref().and_then(|l| l.files.get(key.as_ref())) {
            return Some(Cow::Owned(bytes.clone()));
        }
        self.embedded.get(key)
    }

    fn iter(&self) -> Box<AssetsIter<'_>> {
        self.embedded.iter()
    }

    fn csp_hashes(&self, html_path: &AssetKey) -> Box<dyn Iterator<Item = CspHash<'_>> + '_> {
        self.embedded.csp_hashes(html_path)
    }
}

/// Settings → About shows which interface is in use.
#[tauri::command]
pub fn ui_build(ui: tauri::State<'_, UiUpdates>) -> Option<String> {
    ui.build()
}
