//! The app for other programs: the command of the terminal, the folder that is watched and the local API.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::{fs, io, thread};

use cuebrook_api::{Answer, Ask, Server, new_password};
use cuebrook_library::{Models, Problem, Result, Usual, WatchPlan, Watched};
use cuebrook_models::ModelKind;
use cuebrook_providers::Key;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_dialog::DialogExt;

use crate::commands::Shelf;
use crate::{plugins, settings, speech};

const FILE: &str = "automation.json";
/// The name of the password in the keychain.
const PASSWORD: &str = "local-api";
const PORT: u16 = 8734;

/// What the person chose. Everything starts off.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Plan {
    api: bool,
    port: u16,
    watch: WatchPlan,
    /// The project for what comes without one, and what to call someone without a name, in the language of the interface.
    project: String,
    person: String,
}

impl Default for Plan {
    fn default() -> Self {
        let (project, person) = ("Inbox".into(), "Speaker".into());
        Self { api: false, port: PORT, watch: WatchPlan::default(), project, person }
    }
}

#[derive(Default)]
pub struct Automation {
    plan: Mutex<Plan>,
    server: Mutex<Option<Server>>,
    /// Why the server did not start, when it did not.
    problem: Mutex<Option<Problem>>,
    /// Why the watched folder is not being looked at.
    watch_problem: Mutex<Option<Problem>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationView {
    #[serde(flatten)]
    plan: Plan,
    has_password: bool,
    problem: Option<Problem>,
    watch_problem: Option<Problem>,
    command: CommandView,
}

/// The command of the terminal.
#[derive(Serialize)]
pub struct CommandView {
    /// Where it is, or where it would go. None when this copy of the app cannot have one.
    path: Option<PathBuf>,
    installed: bool,
    /// Its folder is one where a terminal looks.
    found: bool,
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The places where a terminal looks, and that a person can write in without the password of the system.
fn places() -> Vec<PathBuf> {
    // A check never leaves a command in the computer of who runs it.
    if let Some(folder) = std::env::var_os("CUEBROOK_COMMAND_FOLDER") {
        return vec![folder.into()];
    }
    if cfg!(windows) {
        return std::env::var_os("LOCALAPPDATA")
            .map(|folder| PathBuf::from(folder).join("Microsoft/WindowsApps"))
            .into_iter()
            .collect();
    }
    let home = std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/bin"));
    std::iter::once(PathBuf::from("/usr/local/bin")).chain(home).collect()
}

fn name() -> &'static str {
    if cfg!(windows) { "cuebrook.cmd" } else { "cuebrook" }
}

#[cfg(unix)]
fn link(program: &Path, path: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(program, path)
}

/// Windows only lets an administrator make a link, so there it is a small text that calls the program.
#[cfg(windows)]
fn link(program: &Path, path: &Path) -> io::Result<()> {
    fs::write(path, call(&program.display().to_string(), std::env::var("LOCALAPPDATA").ok().as_deref()))
}

/// The terminal of Windows does not read this text as UTF-8, and the folder of a person can have an accent. So that folder is written by the name
/// that the system gives it, and when there is still an accent somewhere the terminal is told how to read.
#[cfg(any(windows, test))]
fn call(program: &str, local: Option<&str>) -> String {
    let escaped = |text: &str| text.replace('%', "%%");
    let inside = local.filter(|local| !local.is_empty()).and_then(|local| program.strip_prefix(local));
    let place = match inside {
        Some(rest) if rest.starts_with('\\') => format!("%LOCALAPPDATA%{}", escaped(rest)),
        _ => escaped(program),
    };
    let read = if place.is_ascii() { "" } else { "@chcp 65001 >nul\r\n" };
    format!("{read}@\"{place}\" %*\r\n")
}

/// Whether what is there is ours. Another program with the same name is never touched.
fn is_ours(path: &Path) -> bool {
    if cfg!(windows) {
        fs::read_to_string(path).is_ok_and(|text| text.contains("cuebrook-cli"))
    } else {
        fs::read_link(path).is_ok_and(|to| to.file_name().is_some_and(|name| name == "cuebrook-cli"))
    }
}

fn is_there(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

fn command_view() -> CommandView {
    // An AppImage lives in a folder that goes away with it.
    if std::env::var_os("APPIMAGE").is_some() || !plugins::command().is_file() {
        return CommandView { path: None, installed: false, found: false };
    }
    let there = places().into_iter().map(|place| place.join(name())).find(|path| is_ours(path));
    let installed = there.is_some();
    let path = there.or_else(|| Some(places().first()?.join(name())));
    let folders =
        std::env::var_os("PATH").map(|all| std::env::split_paths(&all).collect::<Vec<_>>()).unwrap_or_default();
    let found = path.as_deref().and_then(Path::parent).is_some_and(|folder| {
        // An app that was opened by a click has a shorter list than a terminal, that always has this one.
        folder == Path::new("/usr/local/bin") || folders.iter().any(|one| one == folder)
    });
    CommandView { path, installed, found }
}

fn put_command(places: &[PathBuf], program: &Path) -> Result<()> {
    let mut why = Problem::NoPermission;
    for place in places {
        let path = place.join(name());
        if is_there(&path) && !is_ours(&path) {
            continue;
        }
        let put = || -> io::Result<()> {
            fs::create_dir_all(place)?;
            if is_there(&path) {
                fs::remove_file(&path)?;
            }
            link(program, &path)
        };
        match put() {
            Ok(()) => return Ok(()),
            Err(error) => why = error.into(),
        }
    }
    Err(why)
}

fn take_command(places: &[PathBuf]) -> Result<()> {
    for path in places.iter().map(|place| place.join(name())).filter(|path| is_ours(path)) {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn usual<R: Runtime>(app: &AppHandle<R>, plan: &Plan) -> Usual {
    let view = app.state::<Arc<Models>>().view().ok();
    let settings = settings::data_dir().and_then(|dir| settings::load(&dir).ok().flatten());
    let settings: serde_json::Value = settings.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    let wanted = settings["model"].as_str();
    let best = |kind, wanted| view.as_ref().and_then(|view| view.best(kind, wanted)).unwrap_or_default().to_owned();
    Usual {
        model: best(ModelKind::Speech, wanted),
        translator: best(ModelKind::Translation, None),
        project: plan.project.clone(),
        person: plan.person.clone(),
    }
}

impl Automation {
    fn save(&self, plan: &Plan) -> Result<()> {
        let dir = settings::data_dir().ok_or(Problem::NoPermission)?;
        let fresh = dir.join(format!("{FILE}.new"));
        fs::create_dir_all(&dir)?;
        fs::write(&fresh, serde_json::to_vec_pretty(plan).unwrap_or_default())?;
        fs::rename(fresh, dir.join(FILE))?;
        lock(&self.plan).clone_from(plan);
        Ok(())
    }

    /// Starts or stops the server, as the plan says.
    fn listen<R: Runtime>(&self, app: &AppHandle<R>) {
        let mut server = lock(&self.server);
        // The old one leaves before, because the port can be the same.
        *server = None;
        let plan = lock(&self.plan).clone();
        let started = if plan.api { serve(app, &plan).map(Some) } else { Ok(None) };
        let (new, problem) = started.map_or_else(|problem| (None, Some(problem)), |new| (new, None));
        (*server, *lock(&self.problem)) = (new, problem);
    }
}

fn serve<R: Runtime>(app: &AppHandle<R>, plan: &Plan) -> Result<Server> {
    let password = speech::vault().secret(PASSWORD)?.ok_or(Problem::KeyMissing)?;
    let handle = app.clone();
    let answer = move |ask: &Ask| {
        let Ok(library) = handle.state::<Shelf>().get() else { return Answer::bad(503, "library") };
        let plan = lock(&handle.state::<Automation>().plan).clone();
        library.api(ask, &usual(&handle, &plan))
    };
    Server::start(plan.port, password.reveal(), Arc::new(answer)).map_err(|error| match error.kind() {
        io::ErrorKind::AddrInUse => Problem::PortBusy,
        _ => error.into(),
    })
}

/// Reads what was chosen, opens the server when it is on, and looks at the watched folder from time to time.
pub fn start<R: Runtime>(app: &AppHandle<R>) {
    let automation = app.state::<Automation>();
    let file = settings::data_dir().map(|dir| dir.join(FILE));
    if let Some(plan) = file.and_then(|file| fs::read(file).ok()).and_then(|text| serde_json::from_slice(&text).ok()) {
        *lock(&automation.plan) = plan;
    }
    let app = app.clone();
    thread::spawn(move || {
        app.state::<Automation>().listen(&app);
        let mut seen = Watched::default();
        loop {
            let plan = lock(&app.state::<Automation>().plan).clone();
            if let Ok(library) = app.state::<Shelf>().get() {
                // The folder can be in a disk that left. It is looked at again when it is back.
                let looked = library.watch_once(&plan.watch, &mut seen, &usual_when(&app, &plan));
                *lock(&app.state::<Automation>().watch_problem) = looked.err();
            }
            thread::sleep(std::time::Duration::from_secs(3));
        }
    });
}

/// Looking for the models reads the disk, so it is only done when someone watches a folder.
fn usual_when<R: Runtime>(app: &AppHandle<R>, plan: &Plan) -> Usual {
    if plan.watch.on { usual(app, plan) } else { Usual::default() }
}

/// The port closes before the library.
pub fn stop<R: Runtime>(app: &AppHandle<R>) {
    *lock(&app.state::<Automation>().server) = None;
    // The last step of a check leaves nothing in the keychain of who ran it.
    if crate::self_check::task().is_some_and(|task| task == "wait") {
        let _ = speech::vault().remove_secret(PASSWORD);
    }
}

type Desktop<'a> = State<'a, Automation>;

#[tauri::command(async)]
pub fn read_automation(automation: Desktop) -> AutomationView {
    let plan = lock(&automation.plan).clone();
    // The keychain can ask the person, so it is only opened by who uses the API.
    let has_password = plan.api && speech::vault().secret(PASSWORD).is_ok_and(|one| one.is_some());
    let problem = lock(&automation.problem).clone();
    let watch_problem = lock(&automation.watch_problem).clone();
    AutomationView { plan, has_password, problem, watch_problem, command: command_view() }
}

/// Changes what was chosen. A password is made the first time that the API is on.
#[tauri::command(async)]
pub fn set_automation<R: Runtime>(app: AppHandle<R>, automation: Desktop, plan: Plan) -> Result<()> {
    if plan.port < 1_024 || plan.project.trim().is_empty() || plan.person.trim().is_empty() {
        return Err(Problem::Refused(cuebrook_core::Refusal::InvalidId));
    }
    // The folder is only changed by the window of the system, that shows what is being given.
    let before = lock(&automation.plan).clone();
    let mut plan = plan;
    plan.watch.folder.clone_from(&before.watch.folder);
    plan.watch.on &= plan.watch.folder.is_some();
    if plan.api && speech::vault().secret(PASSWORD)?.is_none() {
        make_password()?;
    }
    automation.save(&plan)?;
    if (before.api, before.port) != (plan.api, plan.port) || lock(&automation.problem).is_some() {
        automation.listen(&app);
    }
    let problem = lock(&automation.problem).clone();
    problem.map_or(Ok(()), Err)
}

/// Asks which folder to watch. Says whether one was chosen.
#[tauri::command(async)]
pub fn choose_watched_folder<R: Runtime>(app: AppHandle<R>, automation: Desktop, title: String) -> Result<bool> {
    let chosen = match crate::self_check::chosen_files() {
        Some(files) => files.into_iter().next().and_then(|file| Some(file.parent()?.to_owned())),
        None => app.dialog().file().set_title(title).blocking_pick_folder().and_then(|path| path.into_path().ok()),
    };
    let Some(folder) = chosen else { return Ok(false) };
    let mut plan = lock(&automation.plan).clone();
    plan.watch.folder = Some(folder);
    automation.save(&plan)?;
    Ok(true)
}

fn make_password() -> Result<()> {
    let key = Key::new(&new_password()?).ok_or(Problem::NoVault)?;
    Ok(speech::vault().set_secret(PASSWORD, &key)?)
}

/// Another password. Who had the old one stops being answered now.
#[tauri::command(async)]
pub fn renew_password<R: Runtime>(app: AppHandle<R>, automation: Desktop) -> Result<()> {
    make_password()?;
    automation.listen(&app);
    Ok(())
}

/// The password, for the person to give to another program. It is asked for by a click, and never shown before.
#[tauri::command(async)]
pub fn read_password() -> Result<String> {
    Ok(speech::vault().secret(PASSWORD)?.ok_or(Problem::KeyMissing)?.reveal().to_owned())
}

#[tauri::command(async)]
pub fn set_command(on: bool) -> Result<()> {
    if on { put_command(&places(), &plugins::command()) } else { take_command(&places()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_goes_where_it_can_and_never_over_another_program() {
        let home = tempfile::tempdir().unwrap();
        let program = home.path().join("app/cuebrook-cli");
        let (first, second) = (home.path().join("first"), home.path().join("second"));
        fs::create_dir_all(&first).unwrap();
        fs::write(first.join(name()), "a program of someone else").unwrap();
        let places = [first.clone(), second.clone()];
        put_command(&places, &program).unwrap();
        assert!(is_ours(&second.join(name())) && !is_ours(&first.join(name())));
        put_command(&places, &program).unwrap();
        take_command(&places).unwrap();
        assert!(!is_there(&second.join(name())));
        assert_eq!(fs::read_to_string(first.join(name())).unwrap(), "a program of someone else");
        assert!(put_command(&places[..1], &program).is_err());
    }

    #[test]
    fn the_command_of_windows_finds_a_folder_with_an_accent() {
        let local = Some(r"C:\Users\João\AppData\Local");
        let inside = call(r"C:\Users\João\AppData\Local\Cuebrook\cuebrook-cli.exe", local);
        assert_eq!(inside, "@\"%LOCALAPPDATA%\\Cuebrook\\cuebrook-cli.exe\" %*\r\n");
        let near = call(r"C:\Users\João\AppData\LocalLow\cuebrook-cli.exe", local);
        assert_eq!(near, "@chcp 65001 >nul\r\n@\"C:\\Users\\João\\AppData\\LocalLow\\cuebrook-cli.exe\" %*\r\n");
        assert_eq!(call(r"D:\100%\cuebrook-cli.exe", None), "@\"D:\\100%%\\cuebrook-cli.exe\" %*\r\n");
    }

    #[test]
    fn everything_starts_off() {
        let plan = Plan::default();
        assert!(!plan.api && !plan.watch.on && plan.port == PORT);
        assert!(!serde_json::from_str::<Plan>("{}").unwrap().api);
    }
}
