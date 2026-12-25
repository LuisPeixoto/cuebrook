//! What the interface may ask of the library. Each command is a few lines: the rules live in `cuebrook-library`.
//!
//! `async` puts a command outside the main thread, so a slow disk never freezes the window.

use std::path::PathBuf;
use std::sync::{Arc, PoisonError, RwLock};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use cuebrook_core::{Folder, FolderId, MediaId, Millis, Name, ProjectId, Tag, TagColor, TagId, TrackId};
use cuebrook_library::{Event, ImportView, Library, Pick, Problem, ProjectView, Result};
use cuebrook_media::Tools;
use cuebrook_storage::{NewProject, ProjectEdit, ProjectSummary, Store};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use tauri_plugin_dialog::{DialogExt, FilePath};

use crate::settings;

/// The library, or why there is none. The app opens either way: the interface shows what can be done about it.
pub struct Shelf(RwLock<Result<Arc<Library>>>);

impl Shelf {
    fn get(&self) -> Result<Arc<Library>> {
        self.0.read().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

type Desk<'a> = State<'a, Shelf>;

pub fn open_library<R: Runtime>(app: &AppHandle<R>) {
    app.manage(Shelf(RwLock::new(open(app))));
}

fn open<R: Runtime>(app: &AppHandle<R>) -> Result<Arc<Library>> {
    let dir = settings::data_dir().ok_or(Problem::NoPermission)?;
    let app = app.clone();
    let tell = move |event: Event| drop(app.emit("cuebrook", event));
    Library::open(&dir, Tools::beside_the_app().ok(), tell).map(Arc::new)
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
    let mut place = shelf.0.write().unwrap_or_else(PoisonError::into_inner);
    if !matches!(*place, Err(Problem::LibraryDamaged)) {
        return Err(Problem::NotFound);
    }
    let dir = settings::data_dir().ok_or(Problem::NoPermission)?;
    let newest = Store::backups(&dir)?.into_iter().next().ok_or(Problem::NotFound)?;
    drop(Store::restore(&dir, &newest)?);
    *place = open(&app);
    place.as_ref().map(|_| ()).map_err(Clone::clone)
}

#[derive(Serialize)]
pub struct LibraryView {
    projects: Vec<ProjectSummary>,
    folders: Vec<Folder>,
    tags: Vec<Tag>,
}

#[tauri::command(async)]
pub fn read_library(shelf: Desk) -> Result<LibraryView> {
    let library = shelf.get()?;
    let store = library.store();
    Ok(LibraryView { projects: store.projects()?, folders: store.folders()?, tags: store.tags()? })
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
