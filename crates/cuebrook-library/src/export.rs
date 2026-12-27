use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use cuebrook_core::{LayerId, LayerKind, Moment, Segment, SegmentId};
use cuebrook_documents::{Document, Row, docx, pdf, xlsx};
use cuebrook_subtitles::{Cue, Shown, SubtitleFormat, styled, write};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{Library, Problem, Result, lock, now};

/// Every kind of file that a text can become.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileFormat {
    Srt,
    Vtt,
    Ass,
    Ssa,
    Sbv,
    Txt,
    Csv,
    Json,
    Docx,
    Pdf,
    Xlsx,
}

impl FileFormat {
    /// It can be read as a text, and is not a file of another program.
    pub fn is_text(self) -> bool {
        !matches!(self, Self::Docx | Self::Pdf | Self::Xlsx)
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Docx => "docx",
            Self::Pdf => "pdf",
            Self::Xlsx => "xlsx",
            other => other.subtitles().map_or("txt", SubtitleFormat::extension),
        }
    }

    fn subtitles(self) -> Option<SubtitleFormat> {
        Some(match self {
            Self::Srt => SubtitleFormat::Srt,
            Self::Vtt => SubtitleFormat::Vtt,
            Self::Ass => SubtitleFormat::Ass,
            Self::Ssa => SubtitleFormat::Ssa,
            Self::Sbv => SubtitleFormat::Sbv,
            Self::Txt => SubtitleFormat::Txt,
            Self::Csv => SubtitleFormat::Csv,
            Self::Json => SubtitleFormat::Json,
            Self::Docx | Self::Pdf | Self::Xlsx => return None,
        })
    }
}

/// What to export, and how.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Export {
    pub layer: LayerId,
    /// The one that goes under each text: the original of a translation, or a translation.
    #[serde(default)]
    pub beside: Option<LayerId>,
    pub format: FileFormat,
    /// For the formats that are to be read, and not to be shown over a video.
    #[serde(default)]
    pub times: bool,
    #[serde(default)]
    pub speakers: bool,
    /// Only what is between these moments.
    #[serde(default)]
    pub from: Option<u64>,
    #[serde(default)]
    pub to: Option<u64>,
    /// Only these. Empty is all of them.
    #[serde(default)]
    pub only: Vec<SegmentId>,
    /// The names of the columns of a table, in the language of who exports: start, end, speaker, text and the text beside.
    #[serde(default)]
    pub columns: Option<[String; 5]>,
    /// What the engine heard, with nothing that a person or a review changed.
    #[serde(default)]
    pub verbatim: bool,
}

/// Many files at once.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Batch {
    pub layers: Vec<LayerId>,
    pub formats: Vec<FileFormat>,
    /// `{project}`, `{media}`, `{language}` and `{date}` take their values.
    pub name: String,
    #[serde(default)]
    pub folders: bool,
    #[serde(flatten)]
    pub how: BatchHow,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BatchHow {
    /// The original goes under each translation.
    pub both: bool,
    pub times: bool,
    pub speakers: bool,
    pub from: Option<u64>,
    pub to: Option<u64>,
    pub only: Vec<SegmentId>,
    pub columns: Option<[String; 5]>,
    pub verbatim: bool,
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
        Self::heard(&store, layer)
    }

    /// What was heard, as it was. Who spoke comes from the text, that is where people say it.
    fn heard(store: &cuebrook_storage::Store, layer: LayerId) -> Result<Vec<Segment>> {
        let heard = store.passages(layer)?;
        let new = |from, to, text: &str| Segment::new(from, to, text, cuebrook_core::Origin::Machine);
        Ok(heard.into_iter().map(|one| new(one.from, one.to, &one.text)).collect())
    }

    /// A text in a format that other programs read. What was said is not changed in any of them.
    pub fn text_of(&self, export: &Export) -> Result<String> {
        let bytes = self.bytes_of(export)?;
        String::from_utf8(bytes).map_err(|_| Problem::Unexpected("export: not a text".into()))
    }

    /// The subtitles of a text, for the formats that are subtitles, when they were made.
    fn captions_for(&self, export: &Export) -> Result<Option<Vec<Shown>>> {
        if export.verbatim {
            return Ok(None);
        }
        let store = self.store();
        let layer = store.layer(export.layer)?;
        let id = if layer.kind == LayerKind::Subtitles {
            Some(layer.id)
        } else {
            let found = store.layers(layer.media)?.into_iter();
            found
                .filter(|one| one.kind == LayerKind::Subtitles && one.source == Some(layer.id))
                .map(|one| one.id)
                .next()
        };
        let Some(id) = id else { return Ok(None) };
        let sources: Vec<_> = store.segments(id)?.iter().map(|one| (one.id, one.source)).collect();
        // A selection made in the original is one of its translations, and of the subtitles of them.
        let only: HashSet<_> = export.only.iter().copied().collect();
        let more: HashSet<_> = match layer.source {
            Some(_) if !only.is_empty() => store
                .segments(layer.id)?
                .iter()
                .filter(|one| one.source.is_some_and(|id| only.contains(&id)))
                .map(|one| one.id)
                .collect(),
            _ => HashSet::new(),
        };
        drop(store);
        let (shown, ..) = crate::captions::shown(&self.store, id, export.beside)?;
        let picked = |(one, source): (SegmentId, Option<SegmentId>)| {
            only.is_empty()
                || only.contains(&one)
                || source.is_some_and(|source| only.contains(&source) || more.contains(&source))
        };
        let inside =
            |one: &Shown| export.from.is_none_or(|from| one.to > from) && export.to.is_none_or(|to| one.from < to);
        let list = shown.into_iter().zip(sources).filter(|(one, of)| picked(*of) && inside(one)).map(|(one, _)| one);
        Ok(Some(list.collect()))
    }

    pub(crate) fn rows(&self, export: &Export) -> Result<Vec<Row>> {
        let layer = self.store().layer(export.layer)?;
        let mut segments = self.current(export.layer)?;
        if export.verbatim {
            let mut heard = Self::heard(&self.store(), export.layer)?;
            for one in &mut heard {
                let middle = (one.from + one.to) / 2;
                let same = segments.iter().find(|now| now.from <= middle && middle <= now.to);
                one.speaker = same.and_then(|now| now.speaker);
            }
            // A text that came from a file was never heard.
            if !heard.is_empty() {
                segments = heard;
            }
        }
        let mut under: HashMap<_, Vec<String>> = HashMap::new();
        if let Some(beside) = export.beside {
            let is_source = layer.source == Some(beside);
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
        let names: HashMap<_, _> =
            self.store().speakers(layer.media)?.into_iter().map(|speaker| (speaker.id, speaker.name)).collect();
        let only: HashSet<_> = export.only.iter().collect();
        let inside = |one: &Segment| {
            // A selection made in the original is one of its translations too.
            let picked = only.is_empty() || only.contains(&one.id) || one.source.is_some_and(|id| only.contains(&id));
            picked && export.from.is_none_or(|from| one.to > from) && export.to.is_none_or(|to| one.from < to)
        };
        // Where a text to be read has paragraphs, its passages are together in them.
        let together = matches!(export.format, FileFormat::Txt | FileFormat::Docx | FileFormat::Pdf)
            && export.beside.is_none()
            && segments.iter().any(|one| one.paragraph);
        let mut last = None;
        let mut rows: Vec<Row> = Vec::new();
        for one in segments.iter().filter(|one| !one.text.trim().is_empty() && inside(one)) {
            let row = Row {
                from: one.from,
                // A subtitle of no time is not read by some players.
                to: one.to.max(one.from + 1),
                speaker: one
                    .speaker
                    .and_then(|id| names.get(&id).cloned())
                    .filter(|_| export.speakers)
                    .unwrap_or_default(),
                text: line(&one.text),
                beside: under.get(&one.id).map(|texts| texts.join(" ")),
            };
            match rows.last_mut() {
                Some(open) if together && !one.paragraph && last == Some(one.speaker) => {
                    open.to = row.to;
                    open.text = format!("{} {}", open.text, row.text);
                }
                _ => rows.push(row),
            }
            last = Some(one.speaker);
        }
        Ok(rows)
    }

    pub fn bytes_of(&self, export: &Export) -> Result<Vec<u8>> {
        if let Some(format) = export
            .format
            .subtitles()
            .filter(|format| !matches!(format, SubtitleFormat::Txt | SubtitleFormat::Json | SubtitleFormat::Csv))
            && let Some(shown) = self.captions_for(export)?
        {
            if matches!(format, SubtitleFormat::Ass | SubtitleFormat::Ssa) {
                let style = self.style_for(export.layer)?;
                return Ok(styled(&shown, format, &style).into_bytes());
            }
            let cues: Vec<_> = shown
                .into_iter()
                .map(|one| Cue {
                    from: one.from,
                    to: one.to,
                    text: one.beside.iter().fold(one.text, |text, beside| text + "\n" + beside),
                    speaker: if export.speakers { one.speaker } else { String::new() },
                })
                .collect();
            return Ok(write(&cues, format).into_bytes());
        }
        let rows = self.rows(export)?;
        let Some(format) = export.format.subtitles() else {
            let (layer, media, project, beside) = {
                let store = self.store();
                let layer = store.layer(export.layer)?;
                let media = store.one_media(layer.media)?.media;
                let project = store.project(media.project)?.name;
                let beside = export.beside.map(|id| store.layer(id)).transpose()?;
                (layer, media.name, project, beside)
            };
            let document = Document {
                title: media.into(),
                subtitle: project.into(),
                language: layer.language,
                beside_language: beside.map(|layer| layer.language),
                rows,
                columns: export
                    .columns
                    .clone()
                    .unwrap_or_else(|| ["Start", "End", "Speaker", "Text", "Translation"].map(String::from)),
                times: export.times,
                speakers: export.speakers,
            };
            let written = match export.format {
                FileFormat::Docx => docx(&document),
                FileFormat::Xlsx => xlsx(&document),
                _ => pdf(&document, &mut lock(&self.pages)),
            };
            return written.map_err(|_| Problem::Unexpected("export: not written".into()));
        };
        if format == SubtitleFormat::Json {
            return self.json(export);
        }
        let cues: Vec<_> = rows
            .iter()
            .map(|row| {
                let text = row.beside.iter().fold(row.text.clone(), |text, beside| text + "\n" + beside);
                Cue { from: row.from, to: row.to, text, speaker: row.speaker.clone() }
            })
            .collect();
        if format != SubtitleFormat::Txt {
            return Ok(write(&cues, format).into_bytes());
        }
        let mut out = String::new();
        for cue in &cues {
            let seconds = cue.from / 1_000;
            if export.times {
                let _ = write!(out, "[{:02}:{:02}:{:02}] ", seconds / 3_600, seconds / 60 % 60, seconds % 60);
            }
            if !cue.speaker.is_empty() {
                let _ = write!(out, "{}: ", cue.speaker);
            }
            let _ = writeln!(out, "{}", cue.text);
            if export.beside.is_some() {
                out.push('\n');
            }
        }
        Ok(out.into_bytes())
    }

    /// Everything that is known about a text, for other programs: words, times and confidence too.
    fn json(&self, export: &Export) -> Result<Vec<u8>> {
        let layer = self.store().layer(export.layer)?;
        let rows = self.rows(export)?;
        let segments: HashMap<_, _> =
            self.current(export.layer)?.into_iter().map(|one| ((one.from, line(&one.text)), one)).collect();
        let list: Vec<_> = rows
            .iter()
            .map(|row| {
                let words = segments.get(&(row.from, row.text.clone())).map(|one| &one.words);
                json!({
                    "from": row.from, "to": row.to, "text": row.text, "speaker": row.speaker, "beside": row.beside, "words": words
                })
            })
            .collect();
        let whole = json!({ "language": layer.language, "times": "milliseconds", "segments": list });
        serde_json::to_vec_pretty(&whole).map_err(|_| Problem::Unexpected("export: not written".into()))
    }

    pub fn export(&self, export: &Export, path: &Path) -> Result<()> {
        save(path, &self.bytes_of(export)?)
    }

    /// The names that a batch will give, to show them before.
    pub fn batch_names(&self, batch: &Batch) -> Result<Vec<PathBuf>> {
        Ok(self.plan(batch)?.into_iter().map(|(path, _)| path).collect())
    }

    /// The files that a batch makes, without making them.
    pub fn plan(&self, batch: &Batch) -> Result<Vec<(PathBuf, Export)>> {
        let store = self.store();
        let mut taken = HashSet::new();
        let mut out = Vec::new();
        for id in &batch.layers {
            let layer = store.layer(*id)?;
            let media = store.one_media(layer.media)?.media;
            let project = store.project(media.project)?.name;
            let name = [
                ("{project}", project.as_str()),
                ("{media}", media.name.as_str()),
                ("{language}", &layer.language),
                ("{date}", &date(now())),
            ]
            .iter()
            .fold(batch.name.clone(), |name, (mark, value)| name.replace(mark, value));
            let stem = clean_name(&name);
            for format in &batch.formats {
                let folder = if batch.folders { PathBuf::from(clean_name(&layer.language)) } else { PathBuf::new() };
                let path = (1..)
                    .map(|turn| {
                        let number = if turn > 1 { format!(" {turn}") } else { String::new() };
                        folder.join(format!("{stem}{number}.{}", format.extension()))
                    })
                    .find(|path| taken.insert(path.clone()))
                    .expect("the numbers do not end");
                let how = batch.how.clone();
                out.push((
                    path,
                    Export {
                        layer: *id,
                        beside: layer.source.filter(|_| how.both),
                        format: *format,
                        times: how.times,
                        speakers: how.speakers,
                        verbatim: how.verbatim,
                        from: how.from,
                        to: how.to,
                        only: how.only,
                        columns: how.columns,
                    },
                ));
            }
        }
        Ok(out)
    }

    /// Writes every file of a batch inside a folder. The ones with the same name are replaced, because this is what doing it again means.
    pub fn export_batch(&self, batch: &Batch, folder: &Path) -> Result<usize> {
        let plan = self.plan(batch)?;
        for (path, export) in &plan {
            let whole = folder.join(path);
            fs::create_dir_all(whole.parent().ok_or(Problem::NoPermission)?)?;
            self.export(export, &whole)?;
        }
        Ok(plan.len())
    }
}

/// A name that every system accepts.
pub(crate) fn clean_name(name: &str) -> String {
    let safe: String =
        name.chars()
            .map(|c| {
                if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                    ' '
                } else {
                    c
                }
            })
            .take(150)
            .collect();
    let safe = safe.trim().trim_end_matches('.').trim();
    if safe.is_empty() { "Cuebrook".to_owned() } else { safe.to_owned() }
}

/// `2026-12-26`, UTC.
pub(crate) fn date(at: Moment) -> String {
    // Howard Hinnant's algorithm: the calendar from the days since 1970.
    let days = at.0.div_euclid(86_400_000) + 719_468;
    let (era, of_era) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let part = (5 * of_year + 2) / 153;
    let (day, month) = (of_year - (153 * part + 2) / 5 + 1, if part < 10 { part + 3 } else { part - 9 });
    format!("{:04}-{month:02}-{day:02}", year + era * 400 + i64::from(month <= 2))
}
