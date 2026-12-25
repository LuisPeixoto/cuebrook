//! The shell of the app: it opens the window and answers the few commands the interface may call.

mod self_check;
mod settings;

use tauri::{AppHandle, Theme, WebviewWindow};

#[tauri::command]
fn load_settings() -> Result<Option<String>, String> {
    settings::load(&settings::data_dir().ok_or("The system did not say where to keep the settings.")?)
}

#[tauri::command]
fn save_settings(text: String) -> Result<(), String> {
    settings::save(&settings::data_dir().ok_or("The system did not say where to keep the settings.")?, &text)
}

/// The title bar belongs to the system, so it is told which theme the app shows. "system" gives the choice back to it.
#[tauri::command]
fn set_window_theme(window: WebviewWindow, theme: &str) -> Result<(), String> {
    let theme = match theme {
        "light" => Some(Theme::Light),
        "dark" => Some(Theme::Dark),
        "system" => None,
        _ => return Err("This theme does not exist.".into()),
    };
    window.set_theme(theme).map_err(|error| format!("The window did not change its theme: {error}."))
}

#[tauri::command]
fn self_check_task() -> Option<String> {
    self_check::task()
}

#[tauri::command]
fn finish_self_check(app: AppHandle, passed: bool, report: String) -> Result<(), String> {
    self_check::finish(&app, passed, &report)
}

/// Opens the app and returns when its window closes.
pub fn run() {
    let app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            load_settings,
            save_settings,
            set_window_theme,
            self_check_task,
            finish_self_check
        ])
        .setup(|app| {
            self_check::watch(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(|_, _| {}),
        Err(error) => {
            eprintln!("Cuebrook could not open its window: {error}");
            std::process::exit(1);
        }
    }
}
