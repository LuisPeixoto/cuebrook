//! The check that the built app really opens. With `CUEBROOK_SELF_CHECK=<file>`, the interface measures itself inside the
//! real webview, the report goes to that file, and the app closes with 0 when everything is fine.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::AppHandle;

const PATIENCE: Duration = Duration::from_secs(300);
static DONE: AtomicBool = AtomicBool::new(false);

pub fn report_file() -> Option<PathBuf> {
    std::env::var_os("CUEBROOK_SELF_CHECK").filter(|path| !path.is_empty()).map(PathBuf::from)
}

/// What to do in the check: "views" measures every view, "choose" picks a theme and a language as a person would, and "read"
/// says what the app shows after it opened.
pub fn task() -> Option<String> {
    report_file()?;
    Some(std::env::var("CUEBROOK_SELF_CHECK_TASK").unwrap_or_else(|_| "views".into()))
}

/// The answer to the window of the system that chooses files. It cannot be clicked in a check, so
/// `CUEBROOK_SELF_CHECK_FILES` has the paths, and only during a check.
pub fn chosen_files() -> Option<Vec<PathBuf>> {
    report_file()?;
    std::env::var_os("CUEBROOK_SELF_CHECK_FILES").map(|list| std::env::split_paths(&list).collect())
}

/// In a check, the microphone is a file: `CUEBROOK_FAKE_INPUT`. Nobody is ever recorded by one.
/// A server has no sound card, and there the sound goes to nobody, with the same clock.
pub fn hear_a_file() {
    if report_file().is_some() {
        cuebrook_audio::pretend_without_a_card();
    }
    if let (Some(_), Some(file)) = (report_file(), std::env::var_os("CUEBROOK_FAKE_INPUT")) {
        cuebrook_library::pretend_with(file.into());
    }
}

/// An interface that never answers is a failure too, not a wait without end.
pub fn watch(app: &AppHandle) {
    if let Some(file) = report_file() {
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(PATIENCE);
            if !DONE.swap(true, Ordering::SeqCst) {
                let _ = std::fs::write(file, "The interface did not answer in time.\n");
                app.exit(2);
            }
        });
    }
}

pub fn finish(app: &AppHandle, passed: bool, report: &str) -> Result<(), String> {
    let file = report_file().ok_or("No check was asked for.")?;
    if !DONE.swap(true, Ordering::SeqCst) {
        let written = std::fs::write(file, report);
        app.exit(if passed && written.is_ok() { 0 } else { 1 });
    }
    Ok(())
}
