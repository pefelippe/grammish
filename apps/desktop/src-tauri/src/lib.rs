mod checker;
mod client;
mod monitor;

use checker::Paused;
use tauri::Manager;

/// Pauses (optionally for some minutes) or resumes monitoring.
#[tauri::command]
fn set_paused(app: tauri::AppHandle, paused: tauri::State<Paused>, value: bool, minutes: Option<u64>) {
    paused.set(&app, value, minutes);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let paused = Paused::default();
    tauri::Builder::default()
        .manage(paused.clone())
        .invoke_handler(tauri::generate_handler![set_paused, client::get_settings, client::get_ui_language, client::save_settings, client::set_tone, client::list_providers, client::rewrite])
        .setup(move |app| {
            let client = client::Client::load(app.handle());
            app.manage(client.clone());
            checker::start(app.handle().clone(), paused, client);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Grammish");
}
