//! The commands of the editor: the sound, who speaks, finding and replacing, what changed, and the files that go out and come in.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use cuebrook_audio::{Player, Spot};
use cuebrook_core::find::Query;
use cuebrook_core::{LayerId, MediaId, ProjectId, SegmentId, Speaker, SpeakerId, TaskId};
use cuebrook_library::{
    Arrived, BackupPlan, BackupView, Batch, Comparison, Contents, Difference, Library, Match, Named, Note, Options,
    Place, Problem, Sizes,
};
use cuebrook_storage::Edit;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use tauri_plugin_dialog::DialogExt;

use crate::commands::{Desk, Shelf, reopen};
use crate::text::{one_file, place};

type Result<T> = std::result::Result<T, Problem>;

/// The one sound that plays. Another file takes the place of the one that was open.
#[derive(Default)]
pub struct Sound(Mutex<Option<((MediaId, Copy), Player)>>);

#[derive(Clone, Serialize)]
struct Heard {
    media: MediaId,
    copy: Copy,
    at: u64,
    playing: bool,
    /// No sound card answered.
    silent: bool,
}

/// A check runs in a computer where someone may be sleeping.
fn volume() -> f32 {
    let quiet = crate::self_check::task().is_some() || std::env::var_os("CUEBROOK_QUIET").is_some();
    if quiet { 0.0 } else { 1.0 }
}

/// Which sound of a file. The treated one has a time of its own, and a dubbing has the one of the original.
#[derive(Debug, Clone, std::marker::Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase", tag = "of", content = "layer")]
pub enum Copy {
    Original,
    Treated,
    Dub(LayerId),
}

/// What to play.
#[derive(serde::Deserialize)]
pub struct Play {
    media: MediaId,
    copy: Copy,
    from: u64,
    until: Option<u64>,
    speed: f32,
}

/// Plays from a moment, until another one or the end. The place is told by the event `cuebrook-sound`.
#[tauri::command(async)]
pub fn play_sound<R: Runtime>(app: AppHandle<R>, shelf: Desk, sound: State<Sound>, play: Play) -> Result<()> {
    let Play { media, copy, from, until, speed } = play;
    if !speed.is_finite() || until.is_some_and(|until| until <= from) {
        return Err(Problem::Unexpected("sound: not accepted".into()));
    }
    let mut open = sound.0.lock().unwrap_or_else(PoisonError::into_inner);
    if open.as_ref().is_none_or(|(id, _)| *id != (media, copy)) {
        let library = shelf.get()?;
        let path = match copy {
            Copy::Original => library.light_sound(media)?,
            Copy::Treated => cuebrook_media::light_copy(&library.treated_dir(media)?),
            Copy::Dub(layer) => library.light_dub(media, layer)?,
        };
        let app = app.clone();
        let tell = move |spot: Spot| {
            let Spot { at, playing, silent } = spot;
            drop(app.emit("cuebrook-sound", Heard { media, copy, at, playing, silent }));
        };
        let player = Player::open(&path, volume(), tell).map_err(|_| Problem::SoundNotReady)?;
        *open = Some(((media, copy), player));
    }
    if let Some((_, player)) = open.as_ref() {
        player.play(from, until, speed.clamp(0.5, 2.0));
    }
    Ok(())
}

#[tauri::command(async)]
pub fn pause_sound(sound: State<Sound>) {
    if let Some((_, player)) = sound.0.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
        player.pause();
    }
}

/// Lets the file go, so it can be removed or replaced on Windows too.
pub fn close_sound<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<Sound>();
    let open = state.0.lock().unwrap_or_else(PoisonError::into_inner).take();
    drop(open);
}

#[tauri::command(async)]
pub fn read_speakers(shelf: Desk, media: MediaId) -> Result<Vec<Speaker>> {
    shelf.get()?.speakers(media)
}

#[tauri::command(async)]
pub fn new_speaker(shelf: Desk, media: MediaId, name: &str) -> Result<SpeakerId> {
    shelf.get()?.new_speaker(media, name)
}

#[tauri::command(async)]
pub fn save_speaker(shelf: Desk, media: MediaId, speaker: Speaker) -> Result<()> {
    shelf.get()?.save_speaker(media, &speaker)
}

#[tauri::command(async)]
pub fn merge_speakers(shelf: Desk, media: MediaId, from: SpeakerId, into: SpeakerId) -> Result<()> {
    shelf.get()?.merge_speakers(media, from, into)
}

#[tauri::command(async)]
pub fn compare_transcripts(shelf: Desk, media: MediaId, layers: Vec<LayerId>) -> Result<Comparison> {
    shelf.get()?.compare_transcripts(media, &layers)
}

#[tauri::command(async)]
pub fn settle_transcripts(
    shelf: Desk,
    media: MediaId,
    layers: Vec<LayerId>,
    choices: Vec<(usize, usize)>,
) -> Result<usize> {
    shelf.get()?.settle_transcripts(media, &layers, &choices)
}

#[tauri::command(async)]
pub fn find_text(shelf: Desk, place: Place, query: Query) -> Result<Vec<Match>> {
    shelf.get()?.find(place, &query)
}

#[tauri::command(async)]
pub fn find_files(shelf: Desk, text: &str) -> Result<Vec<Named>> {
    shelf.get()?.named(text)
}

#[tauri::command(async)]
pub fn replace_text(shelf: Desk, query: Query, with: &str, segments: Vec<(LayerId, SegmentId)>) -> Result<usize> {
    shelf.get()?.replace(&query, with, &segments)
}

#[tauri::command(async)]
pub fn read_edits(shelf: Desk, layer: LayerId) -> Result<Vec<Edit>> {
    shelf.get()?.edits(layer)
}

#[tauri::command(async)]
pub fn read_differences(
    shelf: Desk,
    layer: LayerId,
    before: Option<i64>,
    after: Option<i64>,
) -> Result<Vec<Difference>> {
    shelf.get()?.differences(layer, before, after)
}

#[tauri::command(async)]
pub fn restore_text(shelf: Desk, layer: LayerId, edit: Option<i64>, only: Option<SegmentId>) -> Result<()> {
    shelf.get()?.restore_text(layer, edit, only)
}

#[tauri::command(async)]
pub fn hear_again(shelf: Desk, layer: LayerId, ids: Vec<SegmentId>, options: Options) -> Result<TaskId> {
    shelf.get()?.hear_again(layer, &ids, &options)
}

#[tauri::command(async)]
pub fn align_words(shelf: Desk, layer: LayerId, ids: Vec<SegmentId>, options: Options) -> Result<TaskId> {
    shelf.get()?.align(layer, &ids, &options)
}

#[tauri::command(async)]
pub fn other_languages(shelf: Desk, layer: LayerId) -> Result<Vec<(SegmentId, String)>> {
    shelf.get()?.other_languages(layer)
}

pub(crate) fn folder<R: Runtime>(app: &AppHandle<R>, title: &str) -> Option<PathBuf> {
    match crate::self_check::chosen_files() {
        Some(files) => files.first().and_then(|file| file.parent()).map(|dir| dir.join("chosen")),
        None => app.dialog().file().set_title(title).blocking_pick_folder().and_then(|path| path.into_path().ok()),
    }
}

#[tauri::command(async)]
pub fn batch_names(shelf: Desk, batch: Batch) -> Result<Vec<PathBuf>> {
    shelf.get()?.batch_names(&batch)
}

/// Says how many files were written, or none when no folder was chosen.
#[tauri::command(async)]
pub fn export_batch<R: Runtime>(
    app: AppHandle<R>,
    shelf: Desk,
    batch: Batch,
    title: &str,
    show: bool,
) -> Result<Option<usize>> {
    let Some(folder) = folder(&app, title) else { return Ok(None) };
    std::fs::create_dir_all(&folder)?;
    let library = shelf.get()?;
    let count = library.export_batch(&batch, &folder)?;
    // What takes longer, such as sound and video, goes to the same place.
    library.set_video_folder(folder.clone());
    if show {
        crate::commands::show(&folder)?;
    }
    Ok(Some(count))
}

#[tauri::command(async)]
pub fn share_sizes(shelf: Desk, project: ProjectId) -> Result<Sizes> {
    shelf.get()?.share_sizes(project)
}

#[tauri::command(async)]
pub fn share_project<R: Runtime>(
    app: AppHandle<R>,
    shelf: Desk,
    project: ProjectId,
    contents: Contents,
    password: Option<String>,
    title: &str,
) -> Result<bool> {
    let library = shelf.get()?;
    let name = library.store().project(project)?.name;
    let Some(path) = place(&app, title, name.as_str(), "cuebrook") else { return Ok(false) };
    library.share(project, contents, &path, password.as_deref()).map(|()| true)
}

/// The file that asked for a password. It is chosen once, and the password comes after.
#[derive(Default)]
pub struct Asked(std::sync::Mutex<Option<std::path::PathBuf>>);

/// Brings a project in. When it has the original files, asks where they go: they are too large to hide in the folder of the app.
#[tauri::command(async)]
pub fn bring_project<R: Runtime>(
    app: AppHandle<R>,
    shelf: Desk,
    asked: State<'_, Asked>,
    title: &str,
    originals_title: &str,
    password: Option<String>,
) -> Result<Option<Arrived>> {
    let keep = |path| *asked.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = path;
    let path = match &password {
        Some(_) => asked.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone(),
        None => one_file(&app, title, "Cuebrook", &["cuebrook"]),
    };
    let Some(path) = path else { return Ok(None) };
    let library = shelf.get()?;
    let password = password.as_deref();
    let whole = Library::has_originals(&path, password).inspect_err(|problem| {
        keep(matches!(problem, Problem::PasswordNeeded | Problem::WrongPassword).then(|| path.clone()));
    })?;
    let originals = if whole { folder(&app, originals_title) } else { None };
    let arrived = library.bring(&path, originals.as_deref(), password)?;
    keep(None);
    Ok(Some(arrived))
}

#[derive(Serialize)]
pub struct Backups {
    plan: BackupPlan,
    list: Vec<BackupView>,
}

#[tauri::command(async)]
pub fn read_backups(shelf: Desk) -> Result<Backups> {
    let library = shelf.get()?;
    Ok(Backups { plan: library.backup_plan(), list: library.backups() })
}

#[tauri::command(async)]
pub fn set_backup_plan(shelf: Desk, daily: bool, keep: usize) -> Result<()> {
    let library = shelf.get()?;
    library.set_backup_plan(&BackupPlan { daily, keep, ..library.backup_plan() })
}

/// The folder only changes here, where a person points at it.
#[tauri::command(async)]
pub fn choose_backup_folder<R: Runtime>(app: AppHandle<R>, shelf: Desk, title: &str) -> Result<bool> {
    let Some(folder) = folder(&app, title) else { return Ok(false) };
    let library = shelf.get()?;
    library.set_backup_plan(&BackupPlan { folder: Some(folder), ..library.backup_plan() }).map(|()| true)
}

#[tauri::command(async)]
pub fn back_up(shelf: Desk) -> Result<String> {
    shelf.get()?.back_up()
}

/// Puts the library of a backup in the place of the open one, that stays beside it with another name.
#[tauri::command(async)]
pub fn restore_from_backup<R: Runtime>(app: AppHandle<R>, shelf: Desk, name: &str) -> Result<()> {
    let database = shelf.get()?.unpack_backup(name)?;
    close_sound(&app);
    let answer = reopen(&app, &shelf, |dir| Library::restore(dir, &database));
    if answer.is_ok() {
        shelf.journal().write(Note::Restored);
    }
    answer
}

/// Looks once in a while whether the backup of the day is missing. The time of the day does not matter: a computer that was off at
/// 20:00 still gets its copy.
pub fn watch_backups<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(120));
            let shelf = app.state::<Shelf>();
            if let Ok(library) = shelf.get()
                && let Err(problem) = library.back_up_today()
            {
                shelf.journal().write(Note::CommandFailed { command: "backup".into(), code: problem.code() });
            }
        }
    });
}
