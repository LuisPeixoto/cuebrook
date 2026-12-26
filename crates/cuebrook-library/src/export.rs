use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use cuebrook_core::{LayerId, Segment};
use cuebrook_subtitles::{Cue, SubtitleFormat, write};
use serde::Deserialize;

use crate::{Library, Problem, Result};

/// What to export, and how.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Export {
    pub layer: LayerId,
    /// The one that goes under each text: the original of a translation, or a translation.
    #[serde(default)]
    pub beside: Option<LayerId>,
    pub format: SubtitleFormat,
    /// Only for TXT, that has no times of its own.
    #[serde(default)]
    pub times: bool,
}

fn line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Writes to a new file and then swaps it, so a full disk never leaves half of a file in the place of a good one.
pub(crate) fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut name = path.file_name().ok_or(Problem::NoPermission)?.to_owned();
    name.push(".new");
    let fresh = path.with_file_name(name);
    let done = fs::write(&fresh, bytes).and_then(|()| fs::rename(&fresh, path));
    if done.is_err() {
        let _ = fs::remove_file(fresh);
    }
    Ok(done?)
}

impl Library {
    /// The segments of a layer. While a transcription runs, what was heard until now.
    pub(crate) fn current(&self, layer: LayerId) -> Result<Vec<Segment>> {
        let store = self.store();
        let segments = store.segments(layer)?;
        if !segments.is_empty() {
            return Ok(segments);
        }
        let heard = store.passages(layer)?;
        let new = |from, to, text: &str| Segment::new(from, to, text, cuebrook_core::Origin::Machine);
        Ok(heard.into_iter().map(|one| new(one.from, one.to, &one.text)).collect())
    }

    /// A text in a format that other programs read. What was said is not changed in any of them.
    pub fn text_of(&self, export: &Export) -> Result<String> {
        let segments = self.current(export.layer)?;
        let mut under: HashMap<_, Vec<String>> = HashMap::new();
        if let Some(beside) = export.beside {
            let is_source = self.store().layer(export.layer)?.source == Some(beside);
            for one in self.current(beside)? {
                // Both ways: a translation points to its original.
                let key = if is_source { Some(one.id) } else { one.source };
                if let Some(key) = key {
                    under.entry(key).or_default().push(line(&one.text));
                }
            }
            if is_source {
                let of: HashMap<_, _> = segments.iter().filter_map(|one| Some((one.id, one.source?))).collect();
                under = of.into_iter().filter_map(|(id, source)| Some((id, under.get(&source)?.clone()))).collect();
            }
        }
        let cues: Vec<_> = segments
            .iter()
            .filter(|one| !one.text.trim().is_empty())
            .map(|one| {
                let mut text = line(&one.text);
                for other in under.get(&one.id).into_iter().flatten() {
                    text.push('\n');
                    text.push_str(other);
                }
                // A subtitle of no time is not read by some players.
                Cue { from: one.from, to: one.to.max(one.from + 1), text, speaker: String::new() }
            })
            .collect();
        if export.format != SubtitleFormat::Txt {
            return Ok(write(&cues, export.format));
        }
        let mut out = String::new();
        for cue in &cues {
            let seconds = cue.from / 1_000;
            if export.times {
                let _ = write!(out, "[{:02}:{:02}:{:02}] ", seconds / 3_600, seconds / 60 % 60, seconds % 60);
            }
            let _ = writeln!(out, "{}", cue.text);
            if export.beside.is_some() {
                out.push('\n');
            }
        }
        Ok(out)
    }

    pub fn export(&self, export: &Export, path: &Path) -> Result<()> {
        save(path, self.text_of(export)?.as_bytes())
    }
}
