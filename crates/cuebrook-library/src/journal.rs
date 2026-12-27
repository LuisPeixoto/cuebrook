//! The log. Nothing private can enter it because nothing free can: a line is one of the notes below, with numbers and codes.
//! There is no way to write a name, a path or a sentence, by mistake or by an error of the system.

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use cuebrook_core::Moment;
use serde::{Deserialize, Serialize};

use crate::{lock, now};

const FILE: &str = "cuebrook.jsonl";
const LARGEST: u64 = 1024 * 1024;
/// The files that stay behind the current one: `cuebrook.1.jsonl` is the newest.
const OLD_FILES: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Module {
    App,
    Library,
    Import,
    Media,
    Tasks,
    Models,
}

/// The code of a problem, written in the code of the app and never made from an outside text.
pub type Code = std::borrow::Cow<'static, str>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", rename_all_fields = "camelCase", tag = "note")]
pub enum Note {
    Opened {
        version: Code,
    },
    Closed,
    /// The last time, the app did not close by itself: the system, the battery or a fault stopped it.
    ClosedByForce,
    NoTools,
    Migrated {
        from: u32,
        to: u32,
    },
    Restored,
    LibraryProblem {
        code: Code,
    },
    BinEmptied {
        projects: usize,
    },
    CheckedLibrary {
        faults: usize,
    },
    Imported {
        files: usize,
    },
    Prepared {
        seconds: u64,
        took: u64,
    },
    NotPrepared {
        code: Code,
    },
    ModelArrived {
        model: Code,
    },
    ModelNotArrived {
        model: Code,
        code: Code,
    },
    Translated {
        lines: usize,
        took: u64,
    },
    Reviewed {
        suggestions: usize,
        took: u64,
    },
    Understood {
        passages: usize,
        took: u64,
    },
    Compared {
        passages: usize,
        took: u64,
    },
    BackedUp,
    /// A project with a password. Which one is not said.
    ProjectClosed,
    ProjectOpened,
    Rendered {
        seconds: u64,
        took: u64,
    },
    /// A card transcribed the sample: whether it was right, and the milliseconds of each one.
    CardTried {
        right: bool,
        card: u64,
        processor: u64,
    },
    /// A card gave up in the middle of a task, that went on without it.
    CardFell,
    Transcribed {
        seconds: u64,
        took: u64,
    },
    Recorded {
        seconds: u64,
    },
    PeopleFound {
        people: usize,
        took: u64,
    },
    NotTranscribed {
        code: Code,
        again: bool,
    },
    TasksRecovered {
        tasks: usize,
    },
    CommandFailed {
        command: Code,
        code: Code,
    },
}

impl Note {
    pub fn level(&self) -> Level {
        match self {
            Self::NoTools | Self::LibraryProblem { .. } => Level::Error,
            Self::CheckedLibrary { faults } if *faults > 0 => Level::Error,
            Self::ClosedByForce
            | Self::NotPrepared { .. }
            | Self::NotTranscribed { .. }
            | Self::ModelNotArrived { .. }
            | Self::CardFell
            | Self::CommandFailed { .. } => Level::Warning,
            _ => Level::Info,
        }
    }

    pub fn module(&self) -> Module {
        match self {
            Self::Opened { .. } | Self::Closed | Self::ClosedByForce | Self::CommandFailed { .. } => Module::App,
            Self::Migrated { .. }
            | Self::Restored
            | Self::BackedUp
            | Self::ProjectClosed
            | Self::ProjectOpened
            | Self::LibraryProblem { .. }
            | Self::BinEmptied { .. }
            | Self::CheckedLibrary { .. } => Module::Library,
            Self::ModelArrived { .. } | Self::ModelNotArrived { .. } => Module::Models,
            Self::CardTried { .. } | Self::CardFell => Module::Models,
            Self::Reviewed { .. }
            | Self::Understood { .. }
            | Self::Compared { .. }
            | Self::Translated { .. }
            | Self::Rendered { .. }
            | Self::Transcribed { .. }
            | Self::PeopleFound { .. }
            | Self::Recorded { .. }
            | Self::NotTranscribed { .. }
            | Self::TasksRecovered { .. } => Module::Tasks,
            Self::Imported { .. } => Module::Import,
            Self::NoTools | Self::Prepared { .. } | Self::NotPrepared { .. } => Module::Media,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub at: Moment,
    pub level: Level,
    pub module: Module,
    #[serde(flatten)]
    pub note: Note,
}

/// Writing never fails for who writes: an app without a log still works.
#[derive(Debug)]
pub struct Journal {
    dir: PathBuf,
    turn: Mutex<()>,
}

impl Journal {
    /// Opens the log of this folder and says whether the last session was cut.
    pub fn open(dir: &Path, version: &'static str) -> Self {
        let journal = Self { dir: dir.join("logs"), turn: Mutex::default() };
        let cut = journal.read(1).first().is_some_and(|line| line.note != Note::Closed);
        if cut {
            journal.write(Note::ClosedByForce);
        }
        journal.write(Note::Opened { version: version.into() });
        journal
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn write(&self, note: Note) {
        let _turn = lock(&self.turn);
        let line = Line { at: now(), level: note.level(), module: note.module(), note };
        let _ = self.append(&line);
    }

    fn append(&self, line: &Line) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let path = self.dir.join(FILE);
        if fs::metadata(&path).is_ok_and(|details| details.len() > LARGEST) {
            for number in (1..OLD_FILES).rev() {
                let _ = fs::rename(self.old(number), self.old(number + 1));
            }
            fs::rename(&path, self.old(1))?;
        }
        // The line break comes first: a last line that was cut ends there, instead of spoiling this one.
        let text = format!("\n{}", serde_json::to_string(line)?);
        // One write for the whole line, so a crash cuts at most the last one.
        File::options().create(true).append(true).open(path)?.write_all(text.as_bytes())
    }

    fn old(&self, number: u32) -> PathBuf {
        self.dir.join(format!("cuebrook.{number}.jsonl"))
    }

    /// The newest lines first. A line that cannot be understood is left out.
    pub fn read(&self, most: usize) -> Vec<Line> {
        let mut found: Vec<Line> = Vec::new();
        let files = std::iter::once(self.dir.join(FILE)).chain((1..=OLD_FILES).map(|number| self.old(number)));
        for path in files {
            if found.len() >= most {
                break;
            }
            let Ok(file) = File::open(path) else { continue };
            let mut lines: Vec<Line> = BufReader::new(file)
                .lines()
                .map_while(Result::ok)
                .filter_map(|text| serde_json::from_str(&text).ok())
                .collect();
            lines.reverse();
            found.append(&mut lines);
        }
        found.truncate(most);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_line_comes_first_and_a_cut_session_is_noticed() {
        let dir = tempfile::tempdir().unwrap();
        let journal = Journal::open(dir.path(), "1.0.0");
        journal.write(Note::Imported { files: 3 });
        journal.write(Note::Closed);
        let journal = Journal::open(dir.path(), "1.0.0");
        let notes: Vec<_> = journal.read(10).into_iter().map(|line| line.note).collect();
        let opened = Note::Opened { version: "1.0.0".into() };
        assert_eq!(notes, [opened.clone(), Note::Closed, Note::Imported { files: 3 }, opened.clone()]);
        // A session that ends without the last word, with half a line in the file.
        File::options()
            .append(true)
            .open(dir.path().join("logs").join(FILE))
            .unwrap()
            .write_all(b"\n{\"at\":12,")
            .unwrap();
        let journal = Journal::open(dir.path(), "1.0.0");
        let notes: Vec<_> = journal.read(2).into_iter().map(|line| line.note).collect();
        assert_eq!(notes, [opened, Note::ClosedByForce]);
    }

    #[test]
    fn it_never_grows_without_end() {
        let dir = tempfile::tempdir().unwrap();
        let journal = Journal::open(dir.path(), "1.0.0");
        for _ in 0..6 {
            let path = dir.path().join("logs").join(FILE);
            fs::write(&path, vec![b'\n'; usize::try_from(LARGEST).unwrap() + 1]).unwrap();
            journal.write(Note::Restored);
        }
        assert_eq!(fs::read_dir(journal.dir()).unwrap().count(), 1 + OLD_FILES as usize);
        assert_eq!(journal.read(1)[0].note, Note::Restored);
    }
}
