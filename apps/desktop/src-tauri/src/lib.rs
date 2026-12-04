mod auth;
mod checker;
mod monitor;

use checker::Paused;
use std::sync::atomic::Ordering;
use tauri::Manager;

#[tauri::command]
fn set_paused(paused: tauri::State<Paused>, value: bool) {
    paused.0.store(value, Ordering::Relaxed);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let paused = Paused::default();
    tauri::Builder::default()
        .manage(paused.clone())
        .invoke_handler(tauri::generate_handler![set_paused, auth::get_account, auth::sign_in, auth::sign_out])
        .setup(move |app| {
            let auth = auth::Auth::load(app.handle());
            app.manage(auth.clone());
            checker::start(app.handle().clone(), paused, auth);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Grammish");
}
