//! What the interface may ask about models, tasks and transcripts. As in `commands`, the rules are in `cuebrook-library`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use cuebrook_core::{MediaId, TaskId};
use cuebrook_library::{
    Acceleration, AccelerationView, Connection, Event, Found, Hardware, Journal, Local, MOST_TASKS, Measure, Models,
    ModelsView, Motors, Options, Problem, ProviderView, Providers, Result, TaskView, Transcript, Trial, Vault,
    hardware,
};
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use tauri_plugin_dialog::DialogExt;

use crate::commands::Desk;
use crate::settings;

type Rack<'a> = State<'a, Arc<Models>>;

pub fn open_models<R: Runtime>(app: &AppHandle<R>, journal: Arc<Journal>) -> Arc<Models> {
    let dir = settings::data_dir().unwrap_or_else(std::env::temp_dir).join("models");
    let handle = app.clone();
    let models = Arc::new(Models::new(&dir, journal, move |event: Event| drop(handle.emit("cuebrook", event))));
    app.manage(Arc::clone(&models));
    models
}

/// A file that ships with the app. The system is asked first. It does not answer on macOS when there is a symbolic link on the way to
/// the app, nor in a build that was not installed, so the two places where the file can be are looked at too.
pub fn shipped<R: Runtime>(app: &AppHandle<R>, name: &str) -> PathBuf {
    let program = std::env::current_exe().unwrap_or_default();
    let beside = program.parent().map(PathBuf::from).unwrap_or_default();
    let places = [
        app.path().resolve(name, BaseDirectory::Resource).ok(),
        Some(beside.join("../Resources").join(name)),
        Some(beside.join(name)),
    ];
    places.into_iter().flatten().find(|path| path.is_file()).unwrap_or_default()
}

/// The programs and the files that ship with the app.
pub fn engines<R: Runtime>(app: &AppHandle<R>, models: Arc<Models>, journal: &Arc<Journal>) -> Arc<Local> {
    let program = crate::updates::updates_of(app, &models)
        .programs()
        .join(format!("cuebrook-worker{}", std::env::consts::EXE_SUFFIX));
    let voice = shipped(app, "voice.bin");
    let acceleration = acceleration_of(app, &program, &voice, journal);
    Arc::new(Local { models, program, voice, acceleration })
}

/// Transcribes the sample that ships with the app, to see that a model works here and how fast.
#[tauri::command(async)]
pub fn try_sample<R: Runtime>(app: AppHandle<R>, shelf: Desk, models: Rack, id: &str) -> Result<Trial> {
    engines(&app, Arc::clone(&models), &shelf.journal()).try_sample(id)
}

#[tauri::command(async)]
pub fn measure_model<R: Runtime>(app: AppHandle<R>, shelf: Desk, models: Rack, id: &str) -> Result<Measure> {
    engines(&app, Arc::clone(&models), &shelf.journal()).measure(id)
}

#[tauri::command(async)]
pub fn read_acceleration(acceleration: State<'_, Arc<Acceleration>>) -> AccelerationView {
    acceleration.view()
}

#[tauri::command(async)]
pub fn set_acceleration(acceleration: State<'_, Arc<Acceleration>>, allowed: bool, cores: Option<usize>) -> Result<()> {
    acceleration.set(allowed, cores)
}

#[tauri::command(async)]
pub fn set_tasks(acceleration: State<'_, Arc<Acceleration>>, tasks: usize) -> Result<()> {
    acceleration.set_tasks(tasks)
}

/// The next task tries the card again.
#[tauri::command(async)]
pub fn forget_proofs(acceleration: State<'_, Arc<Acceleration>>) -> Result<()> {
    acceleration.forget()
}

#[tauri::command(async)]
pub fn read_models(models: Rack) -> Result<ModelsView> {
    models.view()
}

#[tauri::command(async)]
pub fn download_model(models: Rack, id: &str) -> Result<()> {
    models.download(id)
}

#[tauri::command(async)]
pub fn stop_download(models: Rack, id: &str) {
    models.stop(id);
}

#[tauri::command(async)]
pub fn remove_model(models: Rack, id: &str) -> Result<()> {
    models.remove(id)
}

#[tauri::command(async)]
pub fn verify_model(models: Rack, id: &str) -> Result<bool> {
    models.verify(id)
}

/// Copies a model that the user chooses in the window of the system.
#[tauri::command(async)]
pub fn import_model<R: Runtime>(app: AppHandle<R>, models: Rack, title: String) -> Result<bool> {
    let chosen = app.dialog().file().set_title(title).add_filter("Whisper", &["bin"]).blocking_pick_file();
    let Some(path) = chosen.and_then(|path| path.into_path().ok()) else { return Ok(false) };
    models.import(&path).map(|_| true)
}

/// The folder that was found or chosen. The interface says to use it, and never which one it is.
#[derive(Default)]
pub struct Near(std::sync::Mutex<Option<PathBuf>>);

/// Models that are already in this computer: near by themselves, or in the folder that the person chooses.
#[tauri::command(async)]
pub fn find_models<R: Runtime>(
    app: AppHandle<R>,
    models: Rack,
    near: State<'_, Near>,
    title: Option<String>,
) -> Result<Option<Found>> {
    let found = match title {
        None => {
            let program = std::env::current_exe().ok();
            // Beside the app, and not inside it.
            let depth = if cfg!(target_os = "macos") { 4 } else { 1 };
            models.near(program.as_deref().and_then(|path| path.ancestors().nth(depth)))
        }
        Some(title) => {
            let chosen = match crate::self_check::chosen_files() {
                Some(files) => files.into_iter().next(),
                None => {
                    app.dialog().file().set_title(title).blocking_pick_folder().and_then(|path| path.into_path().ok())
                }
            };
            let Some(folder) = chosen else { return Ok(None) };
            Some(models.found_in(&folder).ok_or(Problem::NoModelsThere)?)
        }
    };
    *near.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = found.as_ref().map(|one| one.folder.clone());
    Ok(found)
}

#[tauri::command(async)]
pub fn bring_models(models: Rack, near: State<'_, Near>) -> Result<Vec<String>> {
    let folder = near.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    models.bring_from(&folder.ok_or(Problem::ModelMissing)?)
}

#[tauri::command(async)]
pub fn set_offline(models: Rack, offline: bool) {
    models.set_offline(offline);
}

#[tauri::command(async)]
pub fn read_hardware() -> Hardware {
    hardware()
}

type Services<'a> = State<'a, Arc<Providers>>;

#[tauri::command(async)]
pub fn read_providers(shelf: Desk, providers: Services) -> Result<Vec<ProviderView>> {
    shelf.get()?.provider_views(&providers)
}

/// The key comes once, from the field where it was pasted, and goes to the keychain. No command gives it back.
#[tauri::command(async)]
pub fn save_key(providers: Services, id: &str, key: &str) -> Result<()> {
    providers.save_key(id, key)
}

#[tauri::command(async)]
pub fn remove_key(providers: Services, id: &str) -> Result<()> {
    providers.remove_key(id)
}

#[tauri::command(async)]
pub fn set_provider(
    providers: Services,
    id: &str,
    model: &str,
    text_model: &str,
    address: &str,
    limit: u64,
) -> Result<()> {
    providers.set(id, model, text_model, address, limit)
}

#[tauri::command(async)]
pub fn test_provider(providers: Services, id: &str) -> Result<u64> {
    providers.test(id)
}

#[tauri::command(async)]
pub fn read_connections(providers: Services) -> Vec<Connection> {
    providers.connections()
}

#[tauri::command(async)]
pub fn read_tasks(shelf: Desk) -> Result<Vec<TaskView>> {
    shelf.get()?.task_views()
}

#[tauri::command(async)]
pub fn transcribe(shelf: Desk, media: Vec<MediaId>, options: Options, priority: i64) -> Result<Vec<TaskId>> {
    shelf.get()?.transcribe(&media, &options, priority)
}

#[tauri::command(async)]
pub fn pause_task(shelf: Desk, id: TaskId) -> Result<()> {
    shelf.get()?.pause_task(id)
}

#[tauri::command(async)]
pub fn resume_task(shelf: Desk, id: TaskId) -> Result<()> {
    shelf.get()?.resume_task(id)
}

#[tauri::command(async)]
pub fn cancel_task(shelf: Desk, id: TaskId) -> Result<()> {
    shelf.get()?.cancel_task(id)
}

#[tauri::command(async)]
pub fn retry_task(shelf: Desk, id: TaskId) -> Result<()> {
    shelf.get()?.retry_task(id)
}

#[tauri::command(async)]
pub fn prioritize_task(shelf: Desk, id: TaskId, priority: i64) -> Result<()> {
    shelf.get()?.prioritize_task(id, priority)
}

#[tauri::command(async)]
pub fn forget_finished(shelf: Desk) -> Result<()> {
    shelf.get()?.forget_finished()
}

/// Saves a table where the user says. Says whether a place was chosen.
#[tauri::command(async)]
pub fn save_table<R: Runtime>(app: AppHandle<R>, name: &str, text: &str) -> Result<bool> {
    let path =
        app.dialog().file().set_file_name(format!("{name}.csv")).add_filter("CSV", &["csv"]).blocking_save_file();
    let Some(path) = path.and_then(|path| path.into_path().ok()) else { return Ok(false) };
    // With the mark, a spreadsheet reads the accents.
    std::fs::write(path, format!("\u{feff}{text}")).map_err(Problem::from).map(|()| true)
}

/// A notice of the system, for who is looking at something else. When the system refuses it, the page of notices still has it.
#[tauri::command(async)]
pub fn notify<R: Runtime>(app: AppHandle<R>, title: &str, body: &str) {
    if crate::self_check::task().is_some() {
        return;
    }
    let mut notice = notify_rust::Notification::new();
    notice.summary(title).body(body);
    // Who it is from. Both systems know the app by its identifier only after it is installed.
    let id = &app.config().identifier;
    #[cfg(target_os = "macos")]
    let _ = notify_rust::set_application(id);
    #[cfg(windows)]
    notice.app_id(id);
    #[cfg(target_os = "linux")]
    notice.appname("Cuebrook").icon(id);
    let _ = notice.show();
}

#[tauri::command(async)]
pub fn hide_finished(shelf: Desk) -> Result<()> {
    shelf.get()?.hide_finished()
}

#[tauri::command(async)]
pub fn read_transcript(shelf: Desk, id: TaskId) -> Result<Transcript> {
    shelf.get()?.transcript(id)
}

/// The text to copy. The window puts it in the clipboard.
/// Gives the library an engine. Without one, tasks wait, and everything else works.
pub fn start_queue<R: Runtime>(
    app: &AppHandle<R>,
    library: &mut cuebrook_library::Library,
    models: Arc<Models>,
    journal: &Arc<Journal>,
) {
    let motors = Arc::new(Motors {
        local: engines(app, Arc::clone(&models), journal),
        providers: providers_of(app, &models),
        extensions: crate::plugins::extensions_of(app, &models),
    });
    match library.start_queue(motors, MOST_TASKS) {
        Ok(()) | Err(Problem::ToolsMissing) => {}
        Err(problem) => eprintln!("The queue did not start: {problem}"),
    }
}

/// The program that can use a video card. On Apple silicon it is the same one. On Windows and Linux it is another, because one that
/// needs Vulkan does not even start where there is none. On a Mac with Intel, no card gave the right text.
fn accelerated(program: &Path) -> Option<PathBuf> {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return Some(program.to_owned());
    }
    let name = format!("cuebrook-worker-vulkan{}", std::env::consts::EXE_SUFFIX);
    Some(program.with_file_name(name)).filter(|other| other.is_file())
}

fn acceleration_of<R: Runtime>(
    app: &AppHandle<R>,
    program: &Path,
    voice: &Path,
    journal: &Arc<Journal>,
) -> Arc<Acceleration> {
    if let Some(acceleration) = app.try_state::<Arc<Acceleration>>() {
        return Arc::clone(&acceleration);
    }
    let dir = settings::data_dir().unwrap_or_else(std::env::temp_dir);
    let journal = Arc::clone(journal);
    let sample = shipped(app, "address.wav");
    let acceleration = Arc::new(Acceleration::new(&dir, accelerated(program), sample, voice.to_owned(), journal));
    app.manage(Arc::clone(&acceleration));
    acceleration
}

/// In a check, another name: it never touches the keys of the person who runs it. It is the one of its folder, because macOS asks the person before
/// a program that was built again reads what the one before kept.
pub fn vault() -> Vault {
    if crate::self_check::task().is_none() {
        return Vault::default();
    }
    let folder = settings::data_dir().and_then(|dir| Some(dir.parent()?.file_name()?.to_string_lossy().into_owned()));
    Vault::named(&format!("Cuebrook check {}", folder.unwrap_or_default()))
}

/// As the models, the same for the whole life of the app. Both go out by the same door.
fn providers_of<R: Runtime>(app: &AppHandle<R>, models: &Arc<Models>) -> Arc<Providers> {
    if let Some(providers) = app.try_state::<Arc<Providers>>() {
        return Arc::clone(&providers);
    }
    let dir = settings::data_dir().unwrap_or_else(std::env::temp_dir);
    let providers = Arc::new(Providers::new(&dir, models.network(), vault()));
    app.manage(Arc::clone(&providers));
    providers
}

/// The library is opened again after a backup takes its place, and the models are the same.
pub fn models_of<R: Runtime>(app: &AppHandle<R>, journal: &Arc<Journal>) -> Arc<Models> {
    match app.try_state::<Arc<Models>>() {
        Some(models) => Arc::clone(&models),
        None => open_models(app, Arc::clone(journal)),
    }
}
