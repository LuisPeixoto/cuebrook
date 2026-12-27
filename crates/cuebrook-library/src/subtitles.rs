use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use cuebrook_core::{
    Format, Glossary, GlossaryId, LayerId, LayerKind, MediaId, Millis, Moment, Name, Origin, Preparation, Probe,
    ProjectId, Rule, Segment, Term, TermId, language_name,
};
use cuebrook_media::signature;
use cuebrook_storage::{NewLayer, NewMedia};
use cuebrook_subtitles::{Encoding, Opened, SubtitleError, read, rows};
use serde::Serialize;

use crate::{Library, Problem, Result, lock};

/// A file of subtitles that was chosen and did not come in yet. Its path stays on this side.
#[derive(Default)]
pub(crate) struct Tray(Mutex<Option<(PathBuf, OpenedView)>>);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedView {
    pub name: String,
    #[serde(flatten)]
    pub opened: Opened,
    /// What the text seems to be in. A person can say another.
    pub language: Option<String>,
}

/// Where the subtitles went.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Kept {
    pub media: MediaId,
    pub layer: LayerId,
}

/// The language of a text, when there is enough of it to tell.
pub(crate) fn language_of<'a>(texts: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut sample = String::new();
    for text in texts {
        sample.push_str(text);
        sample.push(' ');
        if sample.len() > 8_000 {
            break;
        }
    }
    let found = whatlang::detect(&sample).filter(whatlang::Info::is_reliable)?;
    let code = match found.lang().code() {
        "por" => "pt",
        "eng" => "en",
        "spa" => "es",
        "fra" => "fr",
        "deu" => "de",
        "ita" => "it",
        "rus" => "ru",
        "ukr" => "uk",
        "cmn" => "zh",
        "jpn" => "ja",
        "kor" => "ko",
        "ara" => "ar",
        "heb" => "he",
        "hin" => "hi",
        "nld" => "nl",
        "pol" => "pl",
        "tur" => "tr",
        "swe" => "sv",
        "dan" => "da",
        "nob" => "no",
        "fin" => "fi",
        "ces" => "cs",
        "ell" => "el",
        "ron" => "ro",
        "hun" => "hu",
        "vie" => "vi",
        "tha" => "th",
        "ind" => "id",
        "cat" => "ca",
        _ => return None,
    };
    Some(code.to_owned())
}

fn refused(error: SubtitleError) -> Problem {
    match error {
        SubtitleError::TooLarge => Problem::Unexpected("subtitles: too large".into()),
        SubtitleError::Unknown | SubtitleError::NoTimes => Problem::NotSubtitles,
    }
}

fn load(path: &Path) -> Result<Vec<u8>> {
    // The size is asked before the reading: a film chosen by mistake does not go to the memory.
    if fs::metadata(path)?.len() > 64 << 20 {
        return Err(Problem::NotSubtitles);
    }
    Ok(fs::read(path)?)
}

impl Library {
    /// Reads a file of subtitles, to show what is in it before it comes in.
    pub fn open_subtitles(&self, path: &Path) -> Result<()> {
        let opened = read(&load(path)?).map_err(refused)?;
        let language = language_of(opened.cues.iter().map(|cue| cue.text.as_str()));
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        *lock(&self.tray.0) = Some((path.to_owned(), OpenedView { name, opened, language }));
        Ok(())
    }

    pub fn opened_subtitles(&self) -> Option<OpenedView> {
        lock(&self.tray.0).as_ref().map(|(_, view)| view.clone())
    }

    /// Brings the subtitles in, as the text of a file that is there, or alone. The times stay as they came.
    pub fn keep_subtitles(&self, project: ProjectId, media: Option<MediaId>, language: &str) -> Result<Kept> {
        let (path, view) = lock(&self.tray.0).clone().ok_or(Problem::NotFound)?;
        language_name(language).ok_or(Problem::NotFound)?;
        let media = match media {
            Some(media) => media,
            None => {
                let details = fs::metadata(&path)?;
                let stem = path.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                let short: String = stem.chars().take(200).collect();
                let new = NewMedia {
                    name: Name::new(&short).map_err(Problem::Refused)?,
                    path: path
                        .to_str()
                        .ok_or_else(|| Problem::Unexpected("file: name is not Unicode".into()))?
                        .to_owned(),
                    size: details.len(),
                    modified: Moment(0),
                    signature: signature(&mut fs::File::open(&path)?, details.len())?,
                    format: Format::Subtitles,
                    probe: Probe {
                        duration: view.opened.cues.iter().map(|cue| Millis(cue.to)).max(),
                        ..Probe::default()
                    },
                    stream: None,
                };
                let id = self.change(|store, now| store.add_media(project, &[new], now))?[0];
                self.store().set_preparation(id, Preparation::Done)?;
                id
            }
        };
        let layer = NewLayer {
            media,
            kind: LayerKind::Transcript,
            language: language.to_owned(),
            source: None,
            name: view.name.chars().take(120).collect(),
            engine: String::new(),
        };
        let segments: Vec<_> =
            view.opened.cues.iter().map(|cue| Segment::new(cue.from, cue.to, &cue.text, Origin::Imported)).collect();
        let layer = self.change(|store, now| {
            let layer = store.add_layer(&layer, now)?;
            store.add_segments(layer, &segments)?;
            Ok(layer)
        })?;
        *lock(&self.tray.0) = None;
        Ok(Kept { media, layer })
    }

    /// The opened file in another format, and nothing else.
    pub fn convert_subtitles(&self, format: cuebrook_subtitles::SubtitleFormat, path: &Path) -> Result<()> {
        let view = self.opened_subtitles().ok_or(Problem::NotFound)?;
        crate::export::save(path, cuebrook_subtitles::write(&view.opened.cues, format).as_bytes())
    }

    /// Reads a table of terms. The first row says what is in each column: `term`, `rule`, `wrong`, `note` and the code of each language.
    pub fn import_terms(&self, glossary: GlossaryId, path: &Path) -> Result<usize> {
        let (text, _) = Encoding::decode(&load(path)?);
        let rows = rows(&text);
        let head: Vec<_> = rows.first().into_iter().flatten().map(|cell| cell.trim().to_owned()).collect();
        let place = |names: &[&str]| head.iter().position(|cell| names.contains(&cell.to_lowercase().as_str()));
        let term = place(&["term", "termo", "text", "original"]).ok_or(Problem::NotAGlossary)?;
        let (rule, wrong, note) =
            (place(&["rule", "regra"]), place(&["wrong", "errado", "outras formas"]), place(&["note", "nota"]));
        let languages: Vec<_> = head.iter().enumerate().filter(|(_, cell)| language_name(cell).is_some()).collect();
        let mut found = Vec::new();
        for row in rows.iter().skip(1) {
            let cell = |at: Option<usize>| at.and_then(|at| row.get(at)).map(|cell| cell.trim()).unwrap_or_default();
            let text = cell(Some(term));
            if text.is_empty() || text.chars().count() > 300 {
                continue;
            }
            let rule = match cell(rule).to_lowercase().as_str() {
                "keep" | "manter" => Rule::Keep,
                "prefer" | "grafia preferida" | "preferir" => Rule::Prefer,
                _ => Rule::Translate,
            };
            found.push(Term {
                id: TermId::new(),
                text: text.to_owned(),
                rule,
                translations: languages
                    .iter()
                    .map(|(at, language)| ((*language).clone(), cell(Some(*at)).to_owned()))
                    .filter(|(_, text)| !text.is_empty())
                    .collect(),
                wrong: cell(wrong)
                    .split([';', '|'])
                    .map(|one| one.trim().to_owned())
                    .filter(|one| !one.is_empty())
                    .collect(),
                note: cell(note).chars().take(500).collect(),
                category: None,
                office: None,
            });
        }
        if found.is_empty() {
            return Err(Problem::NotAGlossary);
        }
        let mut all: Glossary =
            self.store().glossaries()?.into_iter().find(|one| one.id == glossary).ok_or(Problem::NotFound)?;
        // The same term again takes the place of the one that was there.
        all.terms.retain(|old| !found.iter().any(|new| new.text.to_lowercase() == old.text.to_lowercase()));
        let count = found.len();
        all.terms.extend(found);
        self.save_glossary(&all)?;
        Ok(count)
    }

    pub fn save_glossary(&self, glossary: &Glossary) -> Result<()> {
        let name = Name::new(&glossary.name).map_err(Problem::Refused)?;
        let mut glossary = Glossary { name: name.into(), ..glossary.clone() };
        for term in &mut glossary.terms {
            term.text = term.text.trim().to_owned();
            term.translations.retain(|language, text| language_name(language).is_some() && !text.trim().is_empty());
        }
        glossary.terms.retain(|term| !term.text.is_empty());
        self.change(|store, now| store.save_glossary(&glossary, now))
    }
}
