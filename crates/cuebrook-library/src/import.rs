use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use cuebrook_core::{Check, Format, MediaId, Name, ProjectId};
use cuebrook_media::{Damage, Examined, Tools, scan};
use cuebrook_storage::NewMedia;
use serde::{Deserialize, Serialize};

use crate::{Event, Library, Note, Problem, Result, lock};

/// More files than anyone looks at in a list. The interface says that the list was cut.
const MOST_FILES: usize = 5_000;

/// The table where files wait between being chosen and being accepted. There is one import at a time.
#[derive(Default)]
pub(crate) struct Desk(Mutex<Import>);

#[derive(Default)]
struct Import {
    /// Changes at each import, so the end of an old one never writes over the new.
    turn: u64,
    cancel: Arc<AtomicBool>,
    view: ImportView,
    paths: Vec<PathBuf>,
    examined: Vec<Option<Examined>>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportView {
    /// The name of the folder, when one folder was chosen.
    pub folder: Option<String>,
    /// Still looking for files or examining them.
    pub busy: bool,
    pub files: Vec<ImportFile>,
    pub ignored: usize,
    pub unread: usize,
    pub cut: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportFile {
    pub name: String,
    pub format: Format,
    /// The folder the file is in, only its name.
    pub folder: String,
    /// Empty until the file is examined.
    pub found: Option<FoundFile>,
    /// Why it could not even be opened.
    pub problem: Option<Problem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundFile {
    pub size: u64,
    pub probe: cuebrook_core::Probe,
    pub check: Check,
    pub damage: Option<Damage>,
}

/// A file the user accepted, by its number in the list, and the track to transcribe.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Pick {
    pub file: usize,
    pub stream: Option<u32>,
}

fn last(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

impl Library {
    /// Starts to look at files. What was on the table before leaves it.
    pub fn start_import(&self, chosen: Vec<PathBuf>, subfolders: bool) -> Result<()> {
        let tools = self.tools.clone().ok_or(Problem::ToolsMissing)?;
        let cancel = Arc::new(AtomicBool::new(false));
        let turn = {
            let mut import = lock(&self.import.0);
            import.cancel.store(true, Ordering::Relaxed);
            let folder = match &chosen[..] {
                [one] if one.is_dir() => Some(last(one)),
                _ => None,
            };
            let view = ImportView { folder, busy: true, ..ImportView::default() };
            *import = Import { turn: import.turn + 1, cancel: Arc::clone(&cancel), view, ..Import::default() };
            import.turn
        };
        let (desk, tell) = (Arc::clone(&self.import), Arc::clone(&self.tell));
        thread::spawn(move || {
            desk.examine_all(turn, &tools, &chosen, subfolders, &cancel, &|| tell(Event::Import));
        });
        Ok(())
    }

    pub fn import_view(&self) -> ImportView {
        lock(&self.import.0).view.clone()
    }

    pub fn cancel_import(&self) {
        let mut import = lock(&self.import.0);
        import.cancel.store(true, Ordering::Relaxed);
        *import = Import { turn: import.turn + 1, ..Import::default() };
        drop(import);
        (self.tell)(Event::Import);
    }

    /// The accepted files enter the project together, and their preparation starts.
    pub fn accept_import(&self, project: ProjectId, picks: &[Pick]) -> Result<Vec<MediaId>> {
        let files = {
            let import = lock(&self.import.0);
            picks.iter().map(|pick| import.accepted(*pick)).collect::<Result<Vec<_>>>()?
        };
        let ids = self.change(|store, now| store.add_media(project, &files, now))?;
        self.journal.write(Note::Imported { files: ids.len() });
        self.cancel_import();
        self.worker.wake();
        Ok(ids)
    }
}

impl Library {
    /// Brings one file into a project with nobody looking: for the folder that is watched and for other programs.
    pub fn bring_file(&self, project: ProjectId, path: &std::path::Path) -> Result<MediaId> {
        let path = std::path::absolute(path)?;
        let format = Format::from_file_name(&last(&path)).ok_or(Problem::NoSound)?;
        let tools = self.tools.as_ref().ok_or(Problem::ToolsMissing)?;
        let found = tools.examine(&path, format, &AtomicBool::new(false))?;
        if !found.check.can_import() || found.probe.audio.is_empty() {
            return Err(Problem::NoSound);
        }
        let file = entry(&path, &found, None)?;
        let ids = self.change(|store, now| store.add_media(project, &[file], now))?;
        self.journal.write(Note::Imported { files: 1 });
        self.worker.wake();
        ids.first().copied().ok_or(Problem::NotFound)
    }
}

fn entry(path: &std::path::Path, found: &Examined, stream: Option<u32>) -> Result<NewMedia> {
    // A path that is not Unicode cannot be written in the library. It exists on Linux, and it is said instead of guessed.
    let text = path.to_str().ok_or_else(|| Problem::Unexpected("file: name is not Unicode".into()))?;
    let stem = path.file_stem().map(|name| name.to_string_lossy()).unwrap_or_default();
    let name = Name::new(&stem.chars().filter(|c| !c.is_control()).take(Name::MAX).collect::<String>());
    Ok(NewMedia {
        name: name.map_err(Problem::Refused)?,
        path: text.to_owned(),
        size: found.size,
        modified: found.modified,
        signature: found.signature.clone(),
        format: found.format,
        probe: found.probe.clone(),
        stream,
    })
}

impl Import {
    fn accepted(&self, pick: Pick) -> Result<NewMedia> {
        let path = self.paths.get(pick.file).ok_or(Problem::NotFound)?;
        let found =
            self.examined[pick.file].as_ref().filter(|found| found.check.can_import()).ok_or(Problem::NotFound)?;
        entry(path, found, pick.stream)
    }
}

impl Desk {
    fn examine_all(
        &self,
        turn: u64,
        tools: &Tools,
        chosen: &[PathBuf],
        subfolders: bool,
        cancel: &AtomicBool,
        tell: &dyn Fn(),
    ) {
        // Writes only while this import is still the one on the table.
        let write = |work: &mut dyn FnMut(&mut Import)| {
            let mut import = lock(&self.0);
            let mine = import.turn == turn;
            if mine {
                work(&mut import);
            }
            drop(import);
            if mine {
                tell();
            }
            mine
        };
        // Links are followed and the way is made whole now, so a relative path never depends on where the app started.
        let chosen: Vec<_> =
            chosen.iter().map(|path| std::path::absolute(path).unwrap_or_else(|_| path.clone())).collect();
        let found = scan(&chosen, subfolders, MOST_FILES);
        let files: Vec<_> = found
            .files
            .iter()
            .filter_map(|path| {
                let name = last(path);
                let format = Format::from_file_name(&name)?;
                let folder = path.parent().map(last).unwrap_or_default();
                Some(ImportFile { name, format, folder, found: None, problem: None })
            })
            .collect();
        let formats: Vec<_> = files.iter().map(|file| file.format).collect();
        let listed = write(&mut |import| {
            import.view.files.clone_from(&files);
            (import.view.ignored, import.view.unread, import.view.cut) = (found.ignored, found.unread, found.cut);
            import.examined = vec![None; files.len()];
            import.paths.clone_from(&found.files);
        });
        if !listed {
            return;
        }
        for (index, (path, format)) in found.files.iter().zip(formats).enumerate() {
            let answer = tools.examine(path, format, cancel);
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            write(&mut |import| match &answer {
                Ok(examined) => {
                    import.view.files[index].found = Some(FoundFile {
                        size: examined.size,
                        probe: examined.probe.clone(),
                        check: examined.check,
                        damage: examined.damage,
                    });
                    import.examined[index] = Some(examined.clone());
                }
                Err(error) => {
                    import.view.files[index].problem = Some(match error {
                        cuebrook_media::MediaError::Io(error) => std::io::Error::from(error.kind()).into(),
                        _ => Problem::Unexpected("media: not examined".into()),
                    });
                }
            });
        }
        write(&mut |import| import.view.busy = false);
    }
}
