//! The commands of texts: what people change, translations, glossaries and subtitles.

use std::path::PathBuf;

use cuebrook_core::{Glossary, GlossaryId, LayerId, MediaId, ProjectId, SegmentId, TaskId};
use cuebrook_library::{Change, Export, Kept, LayerView, OpenedView, Problem, SubtitleFormat, TextView, TranslateAsk};
use serde_json::Value;
use tauri::{AppHandle, Runtime};
use tauri_plugin_dialog::DialogExt;

use crate::commands::Desk;

type Result<T> = std::result::Result<T, Problem>;

#[tauri::command(async)]
pub fn read_layers(shelf: Desk, media: MediaId) -> Result<Vec<LayerView>> {
    shelf.get()?.layer_views(media)
}

#[tauri::command(async)]
pub fn read_layer(shelf: Desk, id: LayerId) -> Result<TextView> {
    shelf.get()?.text_view(id)
}

#[tauri::command(async)]
pub fn main_layer(shelf: Desk, media: MediaId) -> Result<Option<LayerId>> {
    shelf.get()?.main_layer(media)
}

#[tauri::command(async)]
pub fn change_text(shelf: Desk, layer: LayerId, change: Change) -> Result<()> {
    shelf.get()?.change_text(layer, &change)
}

#[tauri::command(async)]
pub fn undo_text(shelf: Desk, layer: LayerId, redo: bool) -> Result<Option<String>> {
    shelf.get()?.undo_text(layer, redo)
}

#[tauri::command(async)]
pub fn choose_layer(shelf: Desk, id: LayerId) -> Result<()> {
    shelf.get()?.choose_layer(id)
}

#[tauri::command(async)]
pub fn rename_layer(shelf: Desk, id: LayerId, name: &str) -> Result<()> {
    shelf.get()?.rename_layer(id, name)
}

#[tauri::command(async)]
pub fn remove_layer(shelf: Desk, id: LayerId) -> Result<()> {
    shelf.get()?.remove_layer(id)
}

#[tauri::command(async)]
pub fn translate(shelf: Desk, media: Vec<MediaId>, ask: TranslateAsk) -> Result<Vec<TaskId>> {
    shelf.get()?.translate(&media, &ask)
}

#[tauri::command(async)]
pub fn translate_after(shelf: Desk, task: TaskId, ask: TranslateAsk) -> Result<Vec<TaskId>> {
    shelf.get()?.translate_after(task, &ask)
}

#[tauri::command(async)]
pub fn translate_again(shelf: Desk, layer: LayerId, only: Vec<SegmentId>) -> Result<TaskId> {
    shelf.get()?.translate_again(layer, &only)
}

#[tauri::command(async)]
pub fn read_glossaries(shelf: Desk) -> Result<Vec<Glossary>> {
    Ok(shelf.get()?.store().glossaries()?)
}

#[tauri::command(async)]
pub fn save_glossary(shelf: Desk, glossary: Glossary) -> Result<()> {
    shelf.get()?.save_glossary(&glossary)
}

#[tauri::command(async)]
pub fn remove_glossary(shelf: Desk, id: GlossaryId) -> Result<()> {
    shelf.get()?.change(|store, _| store.remove_glossary(id))
}

/// What a project chose for each step. The interface writes it and reads it, and it is never more than this.
#[tauri::command(async)]
pub fn read_choices(shelf: Desk, project: ProjectId) -> Result<Value> {
    Ok(serde_json::from_str(&shelf.get()?.store().choices(project)?).unwrap_or_default())
}

#[tauri::command(async)]
pub fn set_choices(shelf: Desk, project: ProjectId, choices: Value) -> Result<()> {
    let text = choices.to_string();
    if !choices.is_object() || text.len() > 16_384 {
        return Err(Problem::Unexpected("choices: not accepted".into()));
    }
    shelf.get()?.change(|store, _| store.set_choices(project, &text))
}

pub(crate) fn one_file<R: Runtime>(
    app: &AppHandle<R>,
    title: &str,
    name: &str,
    extensions: &[&str],
) -> Option<PathBuf> {
    match crate::self_check::chosen_files() {
        Some(files) => files.into_iter().next(),
        None => {
            let dialog = app.dialog().file().set_title(title).add_filter(name, extensions);
            dialog.blocking_pick_file().and_then(|path| path.into_path().ok())
        }
    }
}

/// These characters are not allowed in a name on Windows, and a slash is a folder everywhere.
pub(crate) fn file_name(name: &str) -> String {
    name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], " ")
}

/// Asks where to save. In a check, it is beside the files of the check.
pub(crate) fn place<R: Runtime>(app: &AppHandle<R>, title: &str, name: &str, extension: &str) -> Option<PathBuf> {
    let name = file_name(name);
    match crate::self_check::chosen_files() {
        Some(files) => files.first().map(|file| file.with_file_name(format!("exported.{extension}"))),
        None => {
            let dialog = app.dialog().file().set_title(title).set_file_name(format!("{name}.{extension}"));
            let dialog = dialog.add_filter(extension.to_uppercase(), &[extension]);
            dialog.blocking_save_file().and_then(|path| path.into_path().ok())
        }
    }
}

/// Says how many terms came in, or none when nothing was chosen.
#[tauri::command(async)]
pub fn import_terms<R: Runtime>(app: AppHandle<R>, shelf: Desk, id: GlossaryId, title: &str) -> Result<Option<usize>> {
    let Some(path) = one_file(&app, title, "CSV", &["csv", "txt"]) else { return Ok(None) };
    shelf.get()?.import_terms(id, &path).map(Some)
}

#[tauri::command(async)]
pub fn open_subtitles<R: Runtime>(app: AppHandle<R>, shelf: Desk, title: &str) -> Result<bool> {
    let extensions: Vec<_> = SubtitleFormat::ALL.iter().map(|format| format.extension()).collect();
    let Some(path) = one_file(&app, title, "Subtitles", &extensions) else { return Ok(false) };
    shelf.get()?.open_subtitles(&path).map(|()| true)
}

#[tauri::command(async)]
pub fn opened_subtitles(shelf: Desk) -> Result<Option<OpenedView>> {
    Ok(shelf.get()?.opened_subtitles())
}

#[tauri::command(async)]
pub fn keep_subtitles(shelf: Desk, project: ProjectId, media: Option<MediaId>, language: &str) -> Result<Kept> {
    shelf.get()?.keep_subtitles(project, media, language)
}

#[tauri::command(async)]
pub fn convert_subtitles<R: Runtime>(
    app: AppHandle<R>,
    shelf: Desk,
    format: SubtitleFormat,
    title: &str,
) -> Result<bool> {
    let library = shelf.get()?;
    let name = library.opened_subtitles().ok_or(Problem::NotFound)?.name;
    let stem = name.rsplit_once('.').map_or(name.as_str(), |(stem, _)| stem);
    let Some(path) = place(&app, title, stem, format.extension()) else { return Ok(false) };
    library.convert_subtitles(format, &path).map(|()| true)
}

#[tauri::command(async)]
pub fn read_text(shelf: Desk, export: Export) -> Result<String> {
    shelf.get()?.text_of(&export)
}

/// Saves the text where the user says. Says whether a place was chosen.
#[tauri::command(async)]
pub fn export_text<R: Runtime>(
    app: AppHandle<R>,
    shelf: Desk,
    export: Export,
    name: &str,
    title: &str,
) -> Result<bool> {
    let library = shelf.get()?;
    let Some(path) = place(&app, title, name, export.format.extension()) else { return Ok(false) };
    library.export(&export, &path).map(|()| true)
}
