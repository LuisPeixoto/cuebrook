//! What the interface may ask of the library. Each command is a few lines: the rules live in `cuebrook-library`.
//!
//! `async` puts a command outside the main thread, so a slow disk never freezes the window.

use std::path::PathBuf;
use std::sync::{Arc, PoisonError, RwLock};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use cuebrook_core::{Folder, FolderId, MediaId, Millis, Name, ProjectId, Tag, TagColor, TagId, TrackId};
use cuebrook_library::{
    Event, Health, ImportView, Journal, Library, Line, MediaView, Note, Pick, Problem, ProjectView, Result, VaultView,
};
use cuebrook_media::Tools;
use cuebrook_storage::{NewProject, ProjectEdit, ProjectSummary, Store};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use tauri_plugin_dialog::{DialogExt, FilePath};

use crate::settings;

/// The library, or why there is none. The app opens either way: the interface shows what can be done about it.
pub struct Shelf {
    library: RwLock<Result<Arc<Library>>>,
    journal: Arc<Journal>,
}

impl Shelf {
    pub fn get(&self) -> Result<Arc<Library>> {
        self.library.read().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Shelf {
    pub fn journal(&self) -> Arc<Journal> {
        Arc::clone(&self.journal)
    }
}

pub type Desk<'a> = State<'a, Shelf>;

pub fn is_recording<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.try_state::<Shelf>().and_then(|shelf| shelf.get().ok()).is_some_and(|library| library.is_recording())
}

pub fn open_library<R: Runtime>(app: &AppHandle<R>) {
    // Without a folder for the data there is no library either, and the log goes nowhere.
    let dir = settings::data_dir().unwrap_or_else(|| std::env::temp_dir().join("Cuebrook"));
    let journal = Arc::new(Journal::open(&dir, env!("CARGO_PKG_VERSION")));
    app.manage(Shelf { library: RwLock::new(open(app, &journal)), journal });
}

/// Stops what is being prepared and writes the last line of the log. It continues at the next opening.
pub fn close_library<R: Runtime>(app: &AppHandle<R>) {
    let shelf = app.state::<Shelf>();
    let library =
        std::mem::replace(&mut *shelf.library.write().unwrap_or_else(PoisonError::into_inner), Err(Problem::Cancelled));
    if let Ok(mut library) = library {
        // A command can still be reading. What has a password closes now, or at the next opening when someone does not let it go.
        for _ in 0..40 {
            match Arc::try_unwrap(library) {
                Ok(alone) => {
                    alone.shut();
                    break;
                }
                Err(shared) => library = shared,
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    shelf.journal.write(Note::Closed);
}

fn open<R: Runtime>(app: &AppHandle<R>, journal: &Arc<Journal>) -> Result<Arc<Library>> {
    let dir = settings::data_dir().ok_or(Problem::NoPermission)?;
    let handle = app.clone();
    let tell = move |event: Event| drop(handle.emit("cuebrook", event));
    let models = crate::speech::models_of(app, journal);
    let programs = crate::updates::updates_of(app, &models).programs();
    let library =
        Library::open(&dir, Tools::inside(&programs, "").ok(), Arc::clone(journal), tell).map(|mut library| {
            crate::speech::start_queue(app, &mut library, models, journal);
            Arc::new(library)
        });
    if let Err(problem) = &library {
        journal.write(Note::LibraryProblem { code: problem.code() });
    }
    library
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryState {
    problem: Option<Problem>,
    has_tools: bool,
    /// How many copies could take the place of a damaged library.
    backups: usize,
}

#[tauri::command(async)]
pub fn library_state(shelf: Desk) -> LibraryState {
    let library = shelf.get();
    let backups = settings::data_dir().and_then(|dir| Store::backups(&dir).ok()).unwrap_or_default().len();
    LibraryState {
        has_tools: library.as_ref().is_ok_and(|library| library.has_tools()),
        problem: library.err(),
        backups,
    }
}

/// Puts the newest copy in the place of a library that does not open. One that opens is never replaced.
#[tauri::command(async)]
pub fn restore_backup<R: Runtime>(app: AppHandle<R>, shelf: Desk) -> Result<()> {
    let mut place = shelf.library.write().unwrap_or_else(PoisonError::into_inner);
    if !matches!(*place, Err(Problem::LibraryDamaged)) {
        return Err(Problem::NotFound);
    }
    let dir = settings::data_dir().ok_or(Problem::NoPermission)?;
    let newest = Store::backups(&dir)?.into_iter().next().ok_or(Problem::NotFound)?;
    drop(Store::restore(&dir, &newest)?);
    shelf.journal.write(Note::Restored);
    *place = open(&app, &shelf.journal);
    place.as_ref().map(|_| ()).map_err(Clone::clone)
}

/// Closes the library, does something with its folder and opens it again, whatever happened.
pub(crate) fn reopen<R: Runtime>(
    app: &AppHandle<R>,
    shelf: &Shelf,
    work: impl FnOnce(&std::path::Path) -> Result<()>,
) -> Result<()> {
    let dir = settings::data_dir().ok_or(Problem::NoPermission)?;
    let mut place = shelf.library.write().unwrap_or_else(PoisonError::into_inner);
    if let Ok(library) = std::mem::replace(&mut *place, Err(Problem::Cancelled)) {
        // Another command can still be reading. Nothing new starts meanwhile, because this holds the door.
        for _ in 0..100 {
            if Arc::strong_count(&library) == 1 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        if Arc::strong_count(&library) > 1 {
            *place = Ok(library);
            return Err(Problem::Unexpected("library: busy".into()));
        }
    }
    let answer = work(&dir);
    *place = open(app, &shelf.journal);
    place.as_ref().map_err(Clone::clone)?;
    let _ = app.emit("cuebrook", Event::Library);
    answer
}

#[derive(Serialize)]
pub struct LibraryView {
    projects: Vec<ProjectSummary>,
    folders: Vec<Folder>,
    tags: Vec<Tag>,
    vaults: Vec<VaultView>,
}

#[tauri::command(async)]
pub fn read_library(shelf: Desk) -> Result<LibraryView> {
    let library = shelf.get()?;
    let vaults = library.vaults()?;
    let store = library.store();
    Ok(LibraryView { projects: store.projects()?, folders: store.folders()?, tags: store.tags()?, vaults })
}

#[tauri::command(async)]
pub fn create_project(shelf: Desk, new: NewProject) -> Result<ProjectId> {
    shelf.get()?.change(|store, now| store.create_project(&new, now))
}

#[tauri::command(async)]
pub fn edit_project(shelf: Desk, id: ProjectId, edit: ProjectEdit) -> Result<()> {
    shelf.get()?.change(|store, now| store.edit_project(id, &edit, now))
}

#[tauri::command(async)]
pub fn duplicate_project(shelf: Desk, id: ProjectId, name: Name) -> Result<ProjectId> {
    shelf.get()?.duplicate_project(id, &name)
}

#[tauri::command(async)]
pub fn move_project(shelf: Desk, id: ProjectId, folder: Option<FolderId>) -> Result<()> {
    shelf.get()?.change(|store, _| store.move_project(id, folder))
}

#[tauri::command(async)]
pub fn mark_favorite(shelf: Desk, id: ProjectId, favorite: bool) -> Result<()> {
    shelf.get()?.change(|store, _| store.set_favorite(id, favorite))
}

#[tauri::command(async)]
pub fn archive_project(shelf: Desk, id: ProjectId, archived: bool) -> Result<()> {
    shelf.get()?.change(|store, _| store.set_archived(id, archived))
}

#[tauri::command(async)]
pub fn bin_project(shelf: Desk, id: ProjectId) -> Result<()> {
    shelf.get()?.change(|store, now| store.move_to_bin(id, now))
}

#[tauri::command(async)]
pub fn unbin_project(shelf: Desk, id: ProjectId) -> Result<()> {
    shelf.get()?.change(|store, _| store.take_from_bin(id))
}

#[tauri::command(async)]
pub fn remove_project(shelf: Desk, id: ProjectId) -> Result<()> {
    shelf.get()?.remove_project(id)
}

#[tauri::command(async)]
pub fn protect_project(shelf: Desk, id: ProjectId, password: &str) -> Result<()> {
    shelf.get()?.protect(id, password)
}

#[tauri::command(async)]
pub fn change_password(shelf: Desk, id: ProjectId, old: &str, new: &str) -> Result<()> {
    shelf.get()?.change_password(id, old, new)
}

#[tauri::command(async)]
pub fn unprotect_project(shelf: Desk, id: ProjectId, password: &str) -> Result<()> {
    shelf.get()?.unprotect(id, password)
}

#[tauri::command(async)]
pub fn close_project(shelf: Desk, id: ProjectId) -> Result<()> {
    shelf.get()?.close_project(id)
}

#[tauri::command(async)]
pub fn open_project(shelf: Desk, id: ProjectId, password: &str) -> Result<()> {
    shelf.get()?.open_project(id, password)
}

#[tauri::command(async)]
pub fn remove_closed(shelf: Desk, id: ProjectId) -> Result<()> {
    shelf.get()?.remove_closed(id)
}

/// Closes what has a password and is not in use. Says how many are still open.
#[tauri::command(async)]
pub fn close_protected(shelf: Desk) -> Result<usize> {
    shelf.get()?.close_protected()
}

#[tauri::command(async)]
pub fn create_folder(shelf: Desk, name: Name, parent: Option<FolderId>) -> Result<FolderId> {
    shelf.get()?.change(|store, _| store.create_folder(&name, parent))
}

#[tauri::command(async)]
pub fn rename_folder(shelf: Desk, id: FolderId, name: Name) -> Result<()> {
    shelf.get()?.change(|store, _| store.rename_folder(id, &name))
}

#[tauri::command(async)]
pub fn move_folder(shelf: Desk, id: FolderId, to: Option<FolderId>) -> Result<()> {
    shelf.get()?.change(|store, _| store.move_folder(id, to))
}

#[tauri::command(async)]
pub fn remove_folder(shelf: Desk, id: FolderId) -> Result<()> {
    shelf.get()?.change(|store, _| store.remove_folder(id))
}

#[tauri::command(async)]
pub fn create_tag(shelf: Desk, name: Name, color: TagColor) -> Result<TagId> {
    shelf.get()?.change(|store, _| store.tag(&name, color))
}

#[tauri::command(async)]
pub fn remove_tag(shelf: Desk, id: TagId) -> Result<()> {
    shelf.get()?.change(|store, _| store.remove_tag(id))
}

#[tauri::command(async)]
pub fn read_project(shelf: Desk, id: ProjectId) -> Result<ProjectView> {
    shelf.get()?.project_view(id)
}

/// Opens the window of the system to choose files or one folder. Says whether something was chosen.
#[tauri::command(async)]
pub fn choose_media<R: Runtime>(
    app: AppHandle<R>,
    shelf: Desk,
    folder: bool,
    subfolders: bool,
    title: String,
) -> Result<bool> {
    let library = shelf.get()?;
    let chosen = match crate::self_check::chosen_files() {
        Some(files) => files,
        None if folder => paths(app.dialog().file().set_title(title).blocking_pick_folder().into_iter().collect()),
        None => {
            let extensions: Vec<_> =
                cuebrook_core::Format::ALL.iter().flat_map(|format| format.extensions()).copied().collect();
            let dialog = app.dialog().file().set_title(title).add_filter("Media", &extensions);
            paths(dialog.blocking_pick_files().unwrap_or_default())
        }
    };
    if chosen.is_empty() {
        return Ok(false);
    }
    library.start_import(chosen, subfolders)?;
    Ok(true)
}

fn paths(chosen: Vec<FilePath>) -> Vec<PathBuf> {
    chosen.into_iter().filter_map(|path| path.into_path().ok()).collect()
}

#[tauri::command(async)]
pub fn read_import(shelf: Desk) -> Result<ImportView> {
    Ok(shelf.get()?.import_view())
}

#[tauri::command(async)]
pub fn cancel_import(shelf: Desk) -> Result<()> {
    shelf.get()?.cancel_import();
    Ok(())
}

#[tauri::command(async)]
pub fn accept_import(shelf: Desk, project: ProjectId, picks: Vec<Pick>) -> Result<Vec<MediaId>> {
    shelf.get()?.accept_import(project, &picks)
}

/// A file alone, for the pages that are about it and not about its project.
#[tauri::command(async)]
pub fn read_media(shelf: Desk, id: MediaId) -> Result<MediaView> {
    shelf.get()?.media_view(id)
}

#[tauri::command(async)]
pub fn remove_media(shelf: Desk, id: MediaId) -> Result<()> {
    shelf.get()?.remove_media(id)
}

#[tauri::command(async)]
pub fn choose_track(shelf: Desk, id: MediaId, track: TrackId) -> Result<()> {
    shelf.get()?.choose_track(id, track)
}

#[tauri::command(async)]
pub fn prepare_again(shelf: Desk, id: MediaId) -> Result<()> {
    shelf.get()?.prepare_again(id)
}

/// Asks where a lost file is now. Says whether something was chosen.
#[tauri::command(async)]
pub fn find_media<R: Runtime>(app: AppHandle<R>, shelf: Desk, id: MediaId, title: String) -> Result<bool> {
    let library = shelf.get()?;
    let chosen = match crate::self_check::chosen_files() {
        Some(files) => files.into_iter().next(),
        None => app.dialog().file().set_title(title).blocking_pick_file().and_then(|path| path.into_path().ok()),
    };
    match chosen {
        Some(path) => library.relink(id, &path).map(|()| true),
        None => Ok(false),
    }
}

#[tauri::command(async)]
pub fn read_waveform(shelf: Desk, id: MediaId, from: Millis, to: Millis, width: usize) -> Result<Option<Vec<[i8; 2]>>> {
    shelf.get()?.waveform(id, from, to, width)
}

/// Pictures travel inside the text of the answer: they are small, and the page needs no permission to read files.
fn data_url(picture: Option<Vec<u8>>) -> Option<String> {
    picture.map(|bytes| format!("data:image/jpeg;base64,{}", STANDARD.encode(bytes)))
}

#[tauri::command(async)]
pub fn read_picture(shelf: Desk, id: MediaId) -> Result<Option<String>> {
    Ok(data_url(shelf.get()?.picture(id)?))
}

#[tauri::command(async)]
pub fn read_cover(shelf: Desk, id: ProjectId) -> Result<Option<String>> {
    Ok(data_url(shelf.get()?.cover(id)?))
}

#[tauri::command(async)]
pub fn read_health(shelf: Desk) -> Result<Health> {
    shelf.get()?.health()
}

/// The log answers even when the library did not open: that is when it matters most.
#[tauri::command(async)]
pub fn read_log(shelf: Desk) -> Vec<Line> {
    shelf.journal.read(500)
}

#[tauri::command(async)]
pub fn check_library(shelf: Desk) -> Result<usize> {
    shelf.get()?.check()
}

#[tauri::command(async)]
pub fn read_report(shelf: Desk) -> Result<String> {
    shelf.get()?.report()
}

/// Saves what the user has just read, where the user says. Nothing is sent to anyone.
#[tauri::command(async)]
pub fn save_report<R: Runtime>(app: AppHandle<R>, shelf: Desk, title: String) -> Result<bool> {
    let report = shelf.get()?.report()?;
    let dialog = app.dialog().file().set_title(title).set_file_name("cuebrook-report.txt");
    let Some(path) = dialog.blocking_save_file().and_then(|path| path.into_path().ok()) else { return Ok(false) };
    std::fs::write(path, report)?;
    Ok(true)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OwnFolder {
    Home,
    Logs,
}

/// Shows one of the folders of the app in the file manager. The interface says which, never a path.
#[tauri::command(async)]
pub fn open_folder(shelf: Desk, folder: OwnFolder) -> Result<()> {
    let path = match folder {
        OwnFolder::Home => settings::data_dir().ok_or(Problem::NoPermission)?,
        OwnFolder::Logs => shelf.journal.dir().to_owned(),
    };
    show(&path)
}

/// A page of the project that the person asked to see, in the browser of the system. The interface says which, never an address.
#[derive(serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Page {
    Source,
    Releases,
    Plugins,
    CommandLine,
    LocalApi,
}

#[tauri::command(async)]
pub fn open_page(page: Page) -> Result<()> {
    let end = match page {
        Page::Source => "",
        Page::Releases => "/releases",
        Page::Plugins => "/blob/main/docs/guides/plugins.md",
        Page::CommandLine => "/blob/main/docs/guides/command-line.md",
        Page::LocalApi => "/blob/main/docs/guides/local-api.md",
    };
    show(std::path::Path::new(&format!("https://github.com/LuisPeixoto/cuebrook{end}")))
}

/// The texts of the licences that come with the app, by the names that the page of them shows.
#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Notice {
    Cuebrook,
    Packages,
    Ffmpeg,
    Whisper,
    Llama,
    Voices,
    Archivo,
    Twemoji,
}

#[tauri::command(async)]
pub fn read_licence<R: Runtime>(app: AppHandle<R>, name: Notice) -> Result<String> {
    let file = match name {
        Notice::Cuebrook => "LICENCE.txt",
        Notice::Packages => "THIRD-PARTY.txt",
        Notice::Ffmpeg => "FFMPEG-LICENCE.txt",
        Notice::Whisper => "WHISPER-LICENCE.txt",
        Notice::Llama => "LLAMA-LICENCE.txt",
        Notice::Voices => "VOICE-LICENCES.txt",
        Notice::Archivo => "ARCHIVO-LICENCE.txt",
        Notice::Twemoji => "TWEMOJI-LICENCE.txt",
    };
    Ok(std::fs::read_to_string(crate::speech::shipped(&app, file))?)
}

/// Opens a folder in the file manager of the system, or an address in its browser.
pub(crate) fn show(folder: &std::path::Path) -> Result<()> {
    if crate::self_check::task().is_some() {
        return Ok(());
    }
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut shown = std::process::Command::new(program).arg(folder).spawn()?;
    // Someone has to read how it ended, or a finished process stays in the list of the system.
    std::thread::spawn(move || shown.wait());
    Ok(())
}

/// Files are over the window, or left it. Only that is told, never which files.
pub fn dragging<R: Runtime>(app: &AppHandle<R>, over: bool) {
    let _ = app.emit("cuebrook-drag", over);
}

/// The interface decides what to do with what was dropped: it only learns that the import has something new.
pub fn dropped<R: Runtime>(app: &AppHandle<R>, files: Vec<PathBuf>) {
    let app = app.clone();
    std::thread::spawn(move || {
        let started = app.state::<Shelf>().get().and_then(|library| library.start_import(files, true));
        let _ = app.emit("cuebrook-drop", started.err());
    });
}
