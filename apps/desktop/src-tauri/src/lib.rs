mod ai;
mod checker;
mod client;
mod models;
mod monitor;
mod overlay;

use checker::Paused;
use tauri::Manager;

/// Pauses (optionally for some minutes) or resumes monitoring.
#[tauri::command]
fn set_paused(app: tauri::AppHandle, paused: tauri::State<Paused>, value: bool, minutes: Option<u64>) {
    paused.set(&app, value, minutes);
}

/// Where each provider hands out API keys. Fixed, so the UI can't open anything else.
const KEY_PAGES: [(&str, &str); 3] = [
    ("anthropic", "https://console.anthropic.com/settings/keys"),
    ("openai", "https://platform.openai.com/api-keys"),
    ("gemini", "https://aistudio.google.com/apikey"),
];

/// Opens the provider's key page in the default browser.
#[tauri::command]
fn open_key_page(provider: String) -> Result<(), String> {
    let url = KEY_PAGES.iter().find(|(p, _)| *p == provider).map(|(_, u)| *u).ok_or("unknown provider")?;
    open_in_browser(url).map_err(|e| e.to_string())
}

fn open_in_browser(url: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).creation_flags(CREATE_NO_WINDOW).spawn()?;
    }
    #[cfg(target_os = "macos")]
    std::process::Command::new("open").arg(url).spawn()?;
    #[cfg(all(unix, not(target_os = "macos")))]
    std::process::Command::new("xdg-open").arg(url).spawn()?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let paused = Paused::default();
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(paused.clone())
        .invoke_handler(tauri::generate_handler![set_paused, open_key_page, client::get_settings, client::get_ui_language, client::save_settings, client::set_tone, client::list_providers, client::rewrite, client::explain, models::list_models, overlay::apply_suggestion, overlay::dismiss_suggestion])
        .setup(move |app| {
            let client = client::Client::load(app.handle());
            app.manage(client.clone());
            client::panel_on_top(app.handle(), &client.settings());
            if let Err(e) = overlay::create_windows(app.handle()) {
                eprintln!("overlay windows: {e}");
            }
            let overlay = checker::start(app.handle().clone(), paused, client);
            app.manage(overlay);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Grammish");
}
