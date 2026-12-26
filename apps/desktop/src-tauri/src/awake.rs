//! Keeps the computer from sleeping while something is being made. The screen can go dark.

use std::sync::{Mutex, PoisonError};

use tauri::State;

/// Letting go of it lets the computer sleep again. It never outlives the app.
#[derive(Default)]
pub struct Awake(Mutex<Option<Guard>>);

#[cfg(windows)]
struct Guard(#[allow(dead_code, reason = "it works while it exists")] keepawake::KeepAwake);

#[cfg(windows)]
fn hold() -> Option<Guard> {
    let mut how = keepawake::Builder::default();
    how.idle(true).sleep(true).display(false).reason("Working on a recording").app_name("Cuebrook");
    how.create().ok().map(Guard)
}

#[cfg(not(windows))]
struct Guard(std::process::Child);

#[cfg(not(windows))]
fn hold() -> Option<Guard> {
    // Each system has a program for this. Both end by themselves when the app does.
    let id = std::process::id().to_string();
    let mut command = if cfg!(target_os = "macos") {
        let mut command = std::process::Command::new("/usr/bin/caffeinate");
        command.args(["-i", "-w", &id]);
        command
    } else {
        let mut command = std::process::Command::new("systemd-inhibit");
        command.args([
            "--what=idle:sleep",
            "--who=Cuebrook",
            "--why=Working on a recording",
            "tail",
            "-f",
            "/dev/null",
            "--pid",
            &id,
        ]);
        command
    };
    let quiet = std::process::Stdio::null;
    command.stdin(quiet()).stdout(quiet()).stderr(quiet()).spawn().ok().map(Guard)
}

#[cfg(not(windows))]
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The interface says when there is work, and only when the user allowed it.
#[tauri::command(async)]
pub fn keep_awake(awake: State<'_, Awake>, on: bool) {
    let mut place = awake.0.lock().unwrap_or_else(PoisonError::into_inner);
    if on != place.is_some() {
        *place = on.then(hold).flatten();
    }
}
