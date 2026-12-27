//! The commands that make files of video and of sound.

use cuebrook_core::{MediaId, TaskId};
use cuebrook_library::{Problem, RenderAsk, Sample, VideoView};
use tauri::{AppHandle, Runtime};

use crate::commands::Desk;
use crate::text::one_file;

type Result<T> = std::result::Result<T, Problem>;

#[tauri::command(async)]
pub fn read_video(shelf: Desk, media: MediaId) -> Result<VideoView> {
    shelf.get()?.video_view(media)
}

/// Asks where the files go. Says whether a folder was chosen.
#[tauri::command(async)]
pub fn choose_video_folder<R: Runtime>(app: AppHandle<R>, shelf: Desk, title: &str) -> Result<bool> {
    let Some(folder) = crate::editor::folder(&app, title) else { return Ok(false) };
    std::fs::create_dir_all(&folder)?;
    shelf.get()?.set_video_folder(folder);
    Ok(true)
}

#[tauri::command(async)]
pub fn open_video_folder(shelf: Desk) -> Result<()> {
    crate::commands::show(&shelf.get()?.video_folder().ok_or(Problem::NoFolder)?)
}

/// Adds a file of sound to the tracks of a video. Says whether one was chosen.
#[tauri::command(async)]
pub fn choose_sound<R: Runtime>(app: AppHandle<R>, shelf: Desk, media: MediaId, title: &str) -> Result<bool> {
    let ends: Vec<_> = cuebrook_core::Format::ALL.iter().flat_map(|one| one.extensions()).copied().collect();
    let Some(path) = one_file(&app, title, "Audio", &ends) else { return Ok(false) };
    shelf.get()?.add_sound(media, &path).map(|()| true)
}

#[tauri::command(async)]
pub fn render_video(shelf: Desk, ask: RenderAsk) -> Result<Vec<TaskId>> {
    shelf.get()?.render(&ask)
}

/// Makes a few seconds as the whole video will be. The window finds them at `sample`.
#[tauri::command(async)]
pub fn render_sample(shelf: Desk, ask: RenderAsk, at: u64) -> Result<Sample> {
    shelf.get()?.render_sample(&ask, at)
}
