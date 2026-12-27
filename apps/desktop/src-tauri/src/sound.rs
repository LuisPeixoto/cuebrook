//! The sound of a file: listening to what it is made of, treating it in a copy, and taking pieces of it.

use std::sync::Arc;

use cuebrook_core::{MediaId, Millis, TaskId, Treatment};
use cuebrook_library::{Models, Problem, Result, SoundChoice, SoundFile, SoundView};
use tauri::{AppHandle, Runtime, State};

use crate::commands::Desk;
use crate::editor::{close_sound, folder};
use crate::text::{file_name, place};

#[tauri::command(async)]
pub fn read_sound(shelf: Desk, models: State<'_, Arc<Models>>, media: MediaId) -> Result<SoundView> {
    shelf.get()?.sound_view(media, models.separates_voices())
}

#[tauri::command(async)]
pub fn set_sound(shelf: Desk, media: MediaId, choice: SoundChoice) -> Result<()> {
    shelf.get()?.choose_sound(media, choice)
}

#[tauri::command(async)]
pub fn listen_to_sound(shelf: Desk, media: MediaId) -> Result<TaskId> {
    shelf.get()?.listen_to(media)
}

#[tauri::command(async)]
pub fn treat_sound<R: Runtime>(app: AppHandle<R>, shelf: Desk, media: MediaId) -> Result<TaskId> {
    // The old copy gives its place, and Windows does not move a file that is open.
    close_sound(&app);
    shelf.get()?.treat_sound(media)
}

#[tauri::command(async)]
pub fn drop_treated<R: Runtime>(app: AppHandle<R>, shelf: Desk, media: MediaId) -> Result<()> {
    close_sound(&app);
    shelf.get()?.drop_treated(media)
}

/// Writes stretches of a sound as files. One of them asks for a name, and more than one asks for a folder. Says how many are on their way.
#[tauri::command(async)]
pub fn save_sound<R: Runtime>(
    app: AppHandle<R>,
    shelf: Desk,
    media: MediaId,
    treatment: Treatment,
    parts: Vec<(u64, u64)>,
    kind: SoundFile,
    title: &str,
) -> Result<usize> {
    if parts.is_empty() || parts.len() > 100 {
        return Err(Problem::NothingToMake);
    }
    let library = shelf.get()?;
    let name = library.store().one_media(media)?.media.name;
    let name = name.as_str();
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let files = if let [_] = parts.as_slice() {
        let Some(file) = place(&app, title, stem, kind.extension()) else { return Ok(0) };
        vec![file]
    } else {
        let Some(folder) = folder(&app, title) else { return Ok(0) };
        std::fs::create_dir_all(&folder)?;
        let stem = file_name(stem);
        (1..=parts.len()).map(|number| folder.join(format!("{stem} {number}.{}", kind.extension()))).collect()
    };
    for (range, file) in parts.iter().zip(files) {
        library.save_sound(media, &treatment, *range, file, kind)?;
    }
    Ok(parts.len())
}

#[tauri::command(async)]
pub fn save_treatment(shelf: Desk, name: &str, treatment: Treatment) -> Result<()> {
    shelf.get()?.save_treatment(name, &treatment)
}

#[tauri::command(async)]
pub fn remove_treatment(shelf: Desk, id: &str) -> Result<()> {
    shelf.get()?.remove_treatment(id)
}

#[tauri::command(async)]
pub fn read_treated_waveform(shelf: Desk, id: MediaId, from: Millis, to: Millis, width: usize) -> Result<Vec<[i8; 2]>> {
    shelf.get()?.treated_waveform(id, from, to, width)
}
