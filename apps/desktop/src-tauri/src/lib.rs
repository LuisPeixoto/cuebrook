//! The shell of the app: it opens the window and answers the few commands the interface may call.

mod self_check;
mod settings;

use tauri::AppHandle;

#[tauri::command]
fn load_settings() -> Result<Option<String>, String> {
    settings::load(&settings::data_dir().ok_or("The system did not say where to keep the settings.")?)
}

#[tauri::command]
fn save_settings(text: String) -> Result<(), String> {
    settings::save(&settings::data_dir().ok_or("The system did not say where to keep the settings.")?, &text)
}

#[tauri::command]
fn self_check_wanted() -> bool {
    self_check::report_file().is_some()
}

#[tauri::command]
fn finish_self_check(app: AppHandle, passed: bool, report: String) -> Result<(), String> {
    self_check::finish(&app, passed, &report)
}

/// Opens the app and returns when its window closes.
pub fn run() {
    let app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![load_settings, save_settings, self_check_wanted, finish_self_check])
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
