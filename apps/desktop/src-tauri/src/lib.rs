mod ai;
mod autostart;
mod checker;
mod client;
mod dictation;
mod meeting;
mod models;
mod monitor;
mod overlay;
mod ui_update;

use checker::Paused;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

/// Pauses or resumes everything at once: the kill switch.
fn toggle_pause(app: &AppHandle) {
    let paused = app.state::<Paused>();
    let now = paused.check(app);
    paused.set(app, !now, None);
}

/// Brings the panel back from the tray.
fn show_panel(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// The tray icon: a click opens the panel; the menu also pauses or quits
/// (which stops the model server). Closing the panel only hides it.
fn tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Open Grammish", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "Pause or resume (Ctrl+Alt+G)", true, None::<&str>)?;
    let meeting = MenuItem::with_id(app, "meeting", "Start or stop meeting notes", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Grammish", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &pause, &meeting, &quit])?;
    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("Grammish")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_panel(tray.app_handle());
            }
        })
        .on_menu_event(|app, e| match e.id.as_ref() {
        "show" => show_panel(app),
        "pause" => toggle_pause(app),
        "meeting" => {
            let m = app.state::<Arc<meeting::Meetings>>().inner().clone();
            tauri::async_runtime::spawn(async move { m.toggle().await });
        }
        "quit" => app.exit(0),
        _ => {}
    });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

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
    let kill_switch = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyG);
    let pressed = kill_switch.clone();
    let dictate = dictation::shortcut();
    let dictation = Arc::new(dictation::Dictation::default());
    let dictation_keys = dictation.clone();
    // The interface: built in, or a newer signed one published on its own.
    let mut context = tauri::generate_context!();
    let ui = ui_update::UiUpdates::load(&context);
    let embedded = context.set_assets(Box::new(NoAssets));
    context.set_assets(ui.assets(embedded));
    let ui_watch = ui.clone();
    tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, shortcut, event| {
                    if shortcut == &pressed && event.state() == ShortcutState::Pressed {
                        toggle_pause(app);
                    } else if shortcut == &dictate {
                        match event.state() {
                            ShortcutState::Pressed => dictation_keys.pressed(app),
                            ShortcutState::Released => dictation_keys.released(app),
                        }
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(paused.clone())
        .manage(dictation)
        .manage(ui)
        // Closing the panel hides it: Grammish keeps checking from the tray.
        // The captions window too: the meeting goes on.
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" || window.label() == "captions" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![set_paused, open_key_page, client::get_settings, client::get_ui_language, client::save_settings, client::set_tone, client::list_providers, client::rewrite, client::explain, ai::local_status, ai::download_model, ai::cancel_download, ai::debug_info, ai::ai_usage, ai::personal, ai::add_word, ai::remove_word, ai::set_app_off, ai::record_dismiss, ai::forget_dismissed, models::list_models, overlay::apply_suggestion, overlay::dismiss_suggestion, overlay::expand_selection, overlay::fit_selection, overlay::close_selection, overlay::replace_selection, meeting::meeting_status, meeting::meeting_models, meeting::meeting_download, meeting::meeting_cancel_download, meeting::meeting_toggle, meeting::meeting_answer_now, meeting::meeting_hide_captions, meeting::meeting_show_captions, meeting::meeting_open_note, meeting::meeting_recent_notes, meeting::meeting_pick_vault, meeting::meeting_open_vault, ui_update::ui_build])
        .setup(move |app| {
            let ai = Arc::new(ai::Ai::new(app.handle()));
            app.manage(ai.clone());
            let client = client::Client::load(app.handle(), ai);
            app.manage(client.clone());
            let meetings = meeting::Meetings::new(app.handle());
            app.manage(meetings.clone());
            meetings.watch();
            if let Err(e) = app.global_shortcut().register(kill_switch) {
                eprintln!("shortcut: {e}");
            }
            if let Err(e) = tray(app.handle()) {
                eprintln!("tray: {e}");
            }
            if let Err(e) = overlay::create_windows(app.handle()) {
                eprintln!("overlay windows: {e}");
            }
            if let Err(e) = dictation::create_window(app.handle()) {
                eprintln!("dictation window: {e}");
            }
            dictation::sync_shortcut(app.handle(), client.settings().dictation.enabled);
            autostart::sync(client.settings().start_with_pc);
            // The panel starts hidden (tauri.conf.json); started with the
            // computer, it stays in the tray.
            if !autostart::started_minimized() {
                show_panel(app.handle());
            }
            let overlay = checker::start(app.handle().clone(), paused, client);
            app.manage(overlay);
            ui_watch.watch(app.handle());
            Ok(())
        })
        .run(context)
        .expect("error while running Grammish");
}

/// Stands in for the built-in assets for the moment they are moved into the
/// interface-update provider.
struct NoAssets;

impl<R: tauri::Runtime> tauri::Assets<R> for NoAssets {
    fn get(&self, _: &tauri::utils::assets::AssetKey) -> Option<std::borrow::Cow<'_, [u8]>> {
        None
    }
    fn iter(&self) -> Box<tauri::utils::assets::AssetsIter<'_>> {
        Box::new(std::iter::empty())
    }
    fn csp_hashes(&self, _: &tauri::utils::assets::AssetKey) -> Box<dyn Iterator<Item = tauri::utils::assets::CspHash<'_>> + '_> {
        Box::new(std::iter::empty())
    }
}
