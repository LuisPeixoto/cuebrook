//! Dubbing a translation.

use std::sync::Arc;

use cuebrook_core::{LayerId, MediaId, SegmentId, TaskId};
use cuebrook_library::{DubChoice, DubView, Models, Result, SoundFile};
use tauri::{AppHandle, Runtime, State};

use crate::commands::Desk;
use crate::editor::close_sound;
use crate::text::place;

#[tauri::command(async)]
pub fn read_dub(shelf: Desk, models: State<'_, Arc<Models>>, media: MediaId, layer: LayerId) -> Result<DubView> {
    let (installed, languages) = models.speaks();
    shelf.get()?.dub_view(media, layer, installed, models.separates_voices(), &languages)
}

#[tauri::command(async)]
pub fn set_dub(shelf: Desk, layer: LayerId, choice: DubChoice) -> Result<()> {
    shelf.get()?.choose_dub(layer, choice)
}

/// Says the lines that are missing, or these again, and mixes everything.
#[tauri::command(async)]
pub fn make_dub<R: Runtime>(app: AppHandle<R>, shelf: Desk, layer: LayerId, only: Vec<SegmentId>) -> Result<TaskId> {
    // The old mix gives its place, and Windows does not replace a file that is open.
    close_sound(&app);
    shelf.get()?.make_dub(layer, &only)
}

/// None when no place was chosen.
#[tauri::command(async)]
pub fn save_dub<R: Runtime>(
    app: AppHandle<R>,
    shelf: Desk,
    layer: LayerId,
    kind: SoundFile,
    name: &str,
    title: &str,
) -> Result<Option<TaskId>> {
    let Some(file) = place(&app, title, name, kind.extension()) else { return Ok(None) };
    shelf.get()?.save_dub(layer, file, kind).map(Some)
}
