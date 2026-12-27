//! Recording, live text, and the small window with the captions that stays over the other apps.

use std::path::PathBuf;

use cuebrook_core::{MediaId, ProjectId};
use cuebrook_library::{Device, LeftView, Problem, RecordAsk, RecordingView, Result, Wanted, devices};
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition, Runtime, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::commands::Desk;
use crate::settings;

const CAPTIONS: &str = "captions";

#[tauri::command(async)]
pub fn read_devices() -> Vec<Device> {
    devices()
}

#[tauri::command(async)]
pub fn try_sources(shelf: Desk, sources: Vec<Wanted>) -> Result<()> {
    shelf.get()?.try_sources(&sources)
}

#[tauri::command(async)]
pub fn read_levels(shelf: Desk) -> Result<Vec<Vec<f32>>> {
    Ok(shelf.get()?.tried_levels())
}

#[tauri::command(async)]
pub fn start_recording(shelf: Desk, ask: RecordAsk) -> Result<()> {
    shelf.get()?.start_recording(ask)
}

#[tauri::command(async)]
pub fn read_recording(shelf: Desk, after: usize) -> Result<Option<RecordingView>> {
    Ok(shelf.get()?.recording_view(after))
}

#[tauri::command(async)]
pub fn pause_recording(shelf: Desk, paused: bool) -> Result<()> {
    shelf.get()?.pause_recording(paused);
    Ok(())
}

#[tauri::command(async)]
pub fn set_recording_gain(shelf: Desk, source: usize, gain: i32) -> Result<()> {
    shelf.get()?.set_recording_gain(source, gain);
    Ok(())
}

#[tauri::command(async)]
pub fn mark_recording(shelf: Desk, at: Option<u64>, note: &str) -> Result<()> {
    shelf.get()?.mark_recording(at, note)
}

/// Where the recordings go: a folder that the person finds. With a home of its own, everything stays in it.
fn folder<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf> {
    if std::env::var_os("CUEBROOK_HOME").is_none()
        && let Ok(documents) = app.path().document_dir()
    {
        return Ok(documents.join("Cuebrook"));
    }
    settings::data_dir().map(|dir| dir.join("recorded")).ok_or(Problem::NoFolder)
}

#[tauri::command(async)]
pub fn finish_recording<R: Runtime>(app: AppHandle<R>, shelf: Desk) -> Result<MediaId> {
    close_captions(app.clone());
    shelf.get()?.finish_recording(&folder(&app)?)
}

#[tauri::command(async)]
pub fn drop_recording<R: Runtime>(app: AppHandle<R>, shelf: Desk) -> Result<()> {
    close_captions(app);
    shelf.get()?.drop_recording()
}

#[tauri::command(async)]
pub fn erase_recording<R: Runtime>(app: AppHandle<R>, shelf: Desk, media: MediaId) -> Result<()> {
    crate::editor::close_sound(&app);
    shelf.get()?.erase_recording(media, &folder(&app)?)
}

#[tauri::command(async)]
pub fn read_left_recordings(shelf: Desk) -> Result<Vec<LeftView>> {
    Ok(shelf.get()?.left_recordings())
}

#[tauri::command(async)]
pub fn recover_recording<R: Runtime>(
    app: AppHandle<R>,
    shelf: Desk,
    id: MediaId,
    project: ProjectId,
) -> Result<MediaId> {
    shelf.get()?.recover_recording(id, project, &folder(&app)?)
}

#[tauri::command(async)]
pub fn forget_recording(shelf: Desk, id: MediaId) -> Result<()> {
    shelf.get()?.forget_recording(id)
}

fn unexpected(_: tauri::Error) -> Problem {
    Problem::Unexpected("captions: window".into())
}

/// Opens the captions over everything else, at the foot of the screen where the app is.
#[tauri::command(async)]
pub fn open_captions<R: Runtime>(app: AppHandle<R>, title: &str) -> Result<()> {
    if let Some(window) = app.get_webview_window(CAPTIONS) {
        return window.show().and_then(|()| window.set_focus()).map_err(unexpected);
    }
    let screen = app.get_webview_window("main").and_then(|main| main.current_monitor().ok().flatten());
    let (width, height) = (980.0, 210.0);
    let mut window = WebviewWindowBuilder::new(&app, CAPTIONS, WebviewUrl::App("index.html#/floating".into()))
        .title(title)
        .inner_size(width, height)
        .min_inner_size(420.0, 130.0)
        .decorations(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .shadow(true);
    if let Some(screen) = screen {
        let scale = screen.scale_factor();
        let (at, size) = (screen.position().to_logical::<f64>(scale), screen.size().to_logical::<f64>(scale));
        let width = width.min(size.width * 0.92);
        window = window
            .inner_size(width, height)
            .position(at.x + (size.width - width) / 2.0, at.y + size.height - height - 90.0);
    }
    window.build().map(|_| ()).map_err(unexpected)
}

#[tauri::command(async)]
pub fn close_captions<R: Runtime>(app: AppHandle<R>) {
    if let Some(window) = app.get_webview_window(CAPTIONS) {
        let _ = window.close();
    }
}

/// The pointer takes the window with it.
#[tauri::command]
pub fn drag_captions<R: Runtime>(window: WebviewWindow<R>) -> Result<()> {
    if window.label() == CAPTIONS { window.start_dragging().map_err(unexpected) } else { Ok(()) }
}

/// The arrow keys take it too, a little at a time.
#[tauri::command(async)]
pub fn nudge_captions<R: Runtime>(window: WebviewWindow<R>, x: f64, y: f64) -> Result<()> {
    if window.label() != CAPTIONS || !x.is_finite() || !y.is_finite() {
        return Ok(());
    }
    let scale = window.scale_factor().map_err(unexpected)?;
    let at: PhysicalPosition<i32> = window.outer_position().map_err(unexpected)?;
    let at: LogicalPosition<f64> = at.to_logical(scale);
    window
        .set_position(LogicalPosition::new(at.x + x.clamp(-200.0, 200.0), at.y + y.clamp(-200.0, 200.0)))
        .map_err(unexpected)
}

/// The window is as high as its text.
#[tauri::command(async)]
pub fn fit_captions<R: Runtime>(window: WebviewWindow<R>, height: f64) -> Result<()> {
    if window.label() != CAPTIONS || !height.is_finite() {
        return Ok(());
    }
    let scale = window.scale_factor().map_err(unexpected)?;
    let size = window.inner_size().map_err(unexpected)?.to_logical::<f64>(scale);
    window.set_size(LogicalSize::new(size.width, height.clamp(130.0, 640.0))).map_err(unexpected)
}

/// Brings the app back from behind the others.
#[tauri::command(async)]
pub fn show_main<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    let Some(main) = app.get_webview_window("main") else { return Ok(()) };
    main.unminimize().and_then(|()| main.show()).and_then(|()| main.set_focus()).map_err(unexpected)
}
