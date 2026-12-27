//! Who speaks in a recording.

use std::sync::Arc;

use cuebrook_core::{LayerId, MediaId, ProjectId, TaskId};
use cuebrook_library::{Models, Result, VoicesAsk, VoicesView};
use tauri::State;

use crate::commands::Desk;

#[tauri::command(async)]
pub fn read_voices(shelf: Desk, models: State<'_, Arc<Models>>, media: MediaId) -> Result<VoicesView> {
    shelf.get()?.voices_view(media, models.knows_voices())
}

#[tauri::command(async)]
pub fn find_speakers(shelf: Desk, layer: LayerId, ask: VoicesAsk) -> Result<TaskId> {
    shelf.get()?.find_speakers(layer, &ask)
}

#[tauri::command(async)]
pub fn forget_voices(shelf: Desk, project: ProjectId) -> Result<()> {
    shelf.get()?.forget_voices(project)
}
