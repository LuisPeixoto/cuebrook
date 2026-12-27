//! New versions of the app: when to look, and how this copy puts another one in its own place. What may be installed is decided in `cuebrook-library`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use std::{fs, thread};

use base64::Engine as _;
use cuebrook_library::{Keep, Models, Parts, Problem, Result, UpdatePlan, Updates, UpdatesView};
use cuebrook_plugins::Version;
use cuebrook_storage::Store;
use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::commands::Shelf;
use crate::settings;

/// It goes in now, and the app opens again.
#[derive(Default)]
pub struct Restart(AtomicBool);

fn beside() -> PathBuf {
    std::env::current_exe().ok().and_then(|app| Some(app.parent()?.to_owned())).unwrap_or_default()
}

/// The place of this copy, and how it was installed. None when a package of the system looks after it, or when nobody can write there.
fn place() -> Option<(PathBuf, &'static str)> {
    if cfg!(target_os = "macos") {
        let app = beside().ancestors().find(|path| path.extension().is_some_and(|end| end == "app"))?.to_owned();
        // An app that was opened from its disk image, or where macOS put it to be safe, cannot be replaced.
        let there = app.parent()?.join(format!(".cuebrook-{}", std::process::id()));
        fs::File::create_new(&there).ok()?;
        fs::remove_file(there).ok()?;
        return Some((app, "app"));
    }
    if let Some(image) = std::env::var_os("APPIMAGE") {
        return Some((image.into(), "appimage"));
    }
    match bundle_type() {
        Some(BundleType::Nsis) => Some((beside(), "exe")),
        Some(BundleType::Msi) => Some((beside(), "msi")),
        _ => None,
    }
}

/// As the models, the same for the whole life of the app.
pub fn updates_of<R: Runtime>(app: &AppHandle<R>, models: &Arc<Models>) -> Arc<Updates> {
    if let Some(updates) = app.try_state::<Arc<Updates>>() {
        return Arc::clone(&updates);
    }
    let dir = settings::data_dir().unwrap_or_else(std::env::temp_dir);
    let version = env!("CARGO_PKG_VERSION").parse().unwrap_or(Version(0, 0, 0));
    let (kind, network) = (place().map(|(_, kind)| kind), models.network());
    // Only a check has another publisher, that is in this same computer.
    let other = crate::self_check::task().and_then(|_| {
        let key = std::env::var("CUEBROOK_RELEASE_KEY").ok()?;
        let key = base64::engine::general_purpose::STANDARD.decode(key).ok()?;
        Some((key, std::env::var("CUEBROOK_RELEASE_PLACE").ok()?))
    });
    let updates = Arc::new(match other {
        Some((key, place)) => Updates::with(&dir, network, version, kind, &beside(), Some(key), place),
        None => Updates::new(&dir, network, version, kind, &beside()),
    });
    app.manage(Arc::clone(&updates));
    updates
}

fn changed<R: Runtime>(app: &AppHandle<R>) {
    let _ = app.emit("cuebrook", serde_json::json!({ "kind": "updates" }));
}

/// Looks once a day, when the person wants it and has already seen the first page.
pub fn start<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    thread::spawn(move || {
        let Some(updates) = app.try_state::<Arc<Updates>>().map(|one| Arc::clone(&one)) else { return };
        updates.tidy();
        loop {
            // After the window is open and quiet.
            thread::sleep(Duration::from_secs(20));
            let seen = settings::data_dir().and_then(|dir| settings::load(&dir).ok().flatten());
            if seen.is_some_and(|text| text.contains("\"welcomed\":\"yes\"")) && updates.is_due() {
                // No answer is not a problem: it is asked again tomorrow, or by the button.
                if updates.look().is_ok() && updates.plan().components {
                    for one in updates.view().components.iter().filter(|one| one.available.is_some()) {
                        let _ = updates.bring_component(&one.id, &AtomicBool::new(false), &mut |_| {});
                    }
                }
                changed(&app);
            }
            thread::sleep(Duration::from_secs(15 * 60));
        }
    });
}

/// What stays when the app leaves, once the person decided it.
#[derive(Default)]
pub struct Leaving(Mutex<Option<Keep>>);

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeavingView {
    parts: Parts,
    home: PathBuf,
    backup: Option<PathBuf>,
    /// The app can take itself away. When it cannot, the system does, and the page says how.
    itself: bool,
    system: &'static str,
}

#[tauri::command(async)]
pub fn read_leaving(shelf: crate::commands::Desk) -> Result<LeavingView> {
    let library = shelf.get()?;
    Ok(LeavingView {
        parts: library.parts(),
        home: settings::data_dir().ok_or(Problem::NoPermission)?,
        backup: library.backup_plan().folder,
        itself: place().is_some_and(|(_, kind)| kind != "msi"),
        system: std::env::consts::OS,
    })
}

/// Makes the backup, and closes the app. What does not stay is erased after the library is closed.
#[tauri::command(async)]
pub fn uninstall<R: Runtime>(
    app: AppHandle<R>,
    shelf: crate::commands::Desk,
    leaving: State<'_, Leaving>,
    keep: Keep,
    backup: bool,
) -> Result<()> {
    let library = shelf.get()?;
    if library.is_recording() {
        return Err(Problem::AlreadyRecording);
    }
    if backup {
        library.back_up()?;
    }
    drop(library);
    // It would be a name in the terminal that goes nowhere.
    crate::automation::set_command(false)?;
    *leaving.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(keep);
    app.exit(0);
    Ok(())
}

/// The library is closed. Erases what does not stay, and takes the app away. Says whether it is leaving.
pub fn leave<R: Runtime>(app: &AppHandle<R>) -> bool {
    let Some(keep) = app.state::<Leaving>().0.lock().unwrap_or_else(PoisonError::into_inner).take() else {
        return false;
    };
    if let Some(dir) = settings::data_dir()
        && let Err(problem) = cuebrook_library::leave(&dir, keep, &crate::speech::vault())
    {
        eprintln!("Something of Cuebrook stayed: {problem}");
    }
    if let Some((place, kind)) = place()
        && let Err(problem) = take_away(&place, kind)
    {
        eprintln!("The app stayed: {problem}");
    }
    true
}

fn take_away(place: &Path, kind: &str) -> Result<()> {
    match kind {
        "app" => {
            // The bin of the person, where it can still be taken back from.
            let home = PathBuf::from(std::env::var_os("HOME").ok_or(Problem::NoPermission)?);
            let bin = cuebrook_library::free_name(&home.join(".Trash").join("Cuebrook.app"));
            if fs::rename(place, bin).is_err() && crate::self_check::task().is_none() {
                // The system does not let every app write there. The person sees it, and drags it.
                Command::new("/usr/bin/open").arg("-R").arg(place).spawn()?;
            }
        }
        "appimage" => fs::remove_file(place)?,
        "exe" => drop(Command::new(place.join("uninstall.exe")).spawn()?),
        _ => drop(Command::new("cmd").args(["/c", "start", "ms-settings:appsfeatures"]).spawn()?),
    }
    Ok(())
}

/// The library is closed. Puts the new version in the place of this one, when there is one that waits.
pub fn finish<R: Runtime>(app: &AppHandle<R>) {
    let Some(updates) = app.try_state::<Arc<Updates>>() else { return };
    let (Some(file), Some((place, kind))) = (updates.take_waiting(), place()) else { return };
    let again = app.state::<Restart>().0.load(Ordering::SeqCst);
    let journal = app.state::<Shelf>().journal();
    let done = settings::data_dir()
        .ok_or(Problem::NoPermission)
        .and_then(|dir| Ok(Store::keep_copy(&dir)?))
        .and_then(|()| put(&file, &place, kind, again));
    if let Err(problem) = done {
        journal.write(cuebrook_library::Note::CommandFailed { command: "update".into(), code: problem.code() });
        if again {
            let _ = open(&place, kind);
        }
    }
}

fn open(place: &Path, kind: &str) -> Result<()> {
    if crate::self_check::task().is_some() {
        return Ok(());
    }
    match kind {
        "app" => Command::new("/usr/bin/open").arg("-n").arg(place).spawn()?,
        _ => Command::new(place).spawn()?,
    };
    Ok(())
}

fn run(program: &str, arguments: &[&std::ffi::OsStr]) -> Result<()> {
    let ended = Command::new(program).args(arguments).status()?;
    if ended.success() { Ok(()) } else { Err(Problem::Unexpected(format!("update: {program}"))) }
}

fn put(file: &Path, place: &Path, kind: &str, again: bool) -> Result<()> {
    match kind {
        "app" => put_app(file, place)?,
        "appimage" => put_image(file, place)?,
        // The installer waits for the app to leave, shows how it goes, and opens it again.
        "exe" => {
            let mut installer = Command::new(file);
            installer.arg("/P");
            if again {
                installer.arg("/R");
            }
            installer.spawn()?;
            return Ok(());
        }
        _ => {
            Command::new("msiexec").arg("/i").arg(file).arg("/passive").spawn()?;
            return Ok(());
        }
    }
    if again { open(place, kind) } else { Ok(()) }
}

/// The new app is opened and looked at beside the old one, that only leaves when it is right, and comes back when something fails.
fn put_app(file: &Path, place: &Path) -> Result<()> {
    let near = place.parent().ok_or(Problem::NoPermission)?;
    let (fresh, old) = (near.join(".Cuebrook.new"), near.join(".Cuebrook.old"));
    for folder in [&fresh, &old] {
        let _ = fs::remove_dir_all(folder);
    }
    fs::create_dir(&fresh)?;
    let swapped = (|| {
        run("/usr/bin/tar", &["-xzf".as_ref(), file.as_ref(), "-C".as_ref(), fresh.as_ref()])?;
        let app = fresh.join("Cuebrook.app");
        run("/usr/bin/codesign", &["--verify".as_ref(), "--deep".as_ref(), "--strict".as_ref(), app.as_ref()])?;
        fs::rename(place, &old)?;
        fs::rename(&app, place).inspect_err(|_| drop(fs::rename(&old, place)))?;
        Ok(())
    })();
    for folder in [&fresh, &old] {
        let _ = fs::remove_dir_all(folder);
    }
    swapped
}

fn put_image(file: &Path, place: &Path) -> Result<()> {
    let fresh = place.with_extension("new");
    fs::copy(file, &fresh)?;
    #[cfg(unix)]
    fs::set_permissions(&fresh, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    Ok(fs::rename(fresh, place)?)
}

type Desktop<'a> = State<'a, Arc<Updates>>;

#[tauri::command(async)]
pub fn read_updates(updates: Desktop) -> UpdatesView {
    updates.view()
}

#[tauri::command(async)]
pub fn look_for_updates<R: Runtime>(app: AppHandle<R>, updates: Desktop) -> Result<()> {
    updates.look()?;
    changed(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn set_update_plan(updates: Desktop, plan: UpdatePlan) -> Result<()> {
    updates.set_plan(plan)
}

/// How much of a file arrived, some times in a second.
fn told<R: Runtime>(app: &AppHandle<R>, id: &str) -> impl FnMut(u64) {
    let (app, id, mut said) = (app.clone(), format!("update {id}"), std::time::Instant::now());
    move |bytes| {
        if said.elapsed() > Duration::from_millis(250) {
            said = std::time::Instant::now();
            let _ = app.emit("cuebrook", serde_json::json!({ "kind": "arriving", "model": id, "bytes": bytes }));
        }
    }
}

#[tauri::command(async)]
pub fn bring_update<R: Runtime>(app: AppHandle<R>, updates: Desktop) -> Result<()> {
    updates.bring_app(&AtomicBool::new(false), &mut told(&app, "app"))?;
    changed(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn bring_component<R: Runtime>(app: AppHandle<R>, updates: Desktop, id: &str) -> Result<()> {
    updates.bring_component(id, &AtomicBool::new(false), &mut told(&app, id))?;
    changed(&app);
    Ok(())
}

/// Installs when the app closes, or now.
#[tauri::command(async)]
pub fn install_update<R: Runtime>(app: AppHandle<R>, updates: Desktop, now: bool, on: bool) -> Result<()> {
    updates.wait(on || now)?;
    changed(&app);
    if now {
        if crate::commands::is_recording(&app) {
            return Err(Problem::AlreadyRecording);
        }
        app.state::<Restart>().0.store(true, Ordering::SeqCst);
        app.exit(0);
    }
    Ok(())
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    fn app(dir: &Path, text: &str) -> PathBuf {
        let app = dir.join("Cuebrook.app");
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::copy("/usr/bin/true", app.join("Contents/MacOS/cuebrook")).unwrap();
        let plist = format!(
            "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleExecutable</key><string>cuebrook</string><key>CFBundleIdentifier</key><string>test.{text}</string></dict></plist>"
        );
        fs::write(app.join("Contents/Info.plist"), plist).unwrap();
        run("/usr/bin/codesign", &["--force".as_ref(), "--sign".as_ref(), "-".as_ref(), app.as_ref()]).unwrap();
        app
    }

    fn packed(dir: &Path) -> PathBuf {
        let file = dir.join("new.tar.gz");
        run("/usr/bin/tar", &["-czf".as_ref(), file.as_ref(), "-C".as_ref(), dir.as_ref(), "Cuebrook.app".as_ref()])
            .unwrap();
        file
    }

    #[test]
    fn a_new_app_takes_the_place_only_when_it_is_right() {
        let (here, there) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (old, new) = (app(here.path(), "old"), app(there.path(), "new"));
        let read = || fs::read_to_string(old.join("Contents/Info.plist")).unwrap();
        // A file that changed after it was signed.
        fs::write(new.join("Contents/Info.plist"), "<plist/>").unwrap();
        assert!(put_app(&packed(there.path()), &old).is_err());
        assert!(read().contains("test.old"), "the old one stays");
        fs::remove_dir_all(&new).unwrap();
        app(there.path(), "new");
        put_app(&packed(there.path()), &old).unwrap();
        assert!(read().contains("test.new"));
        assert_eq!(fs::read_dir(here.path()).unwrap().count(), 1, "nothing is left beside it");
    }
}
