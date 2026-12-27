//! Subtitles in the library: made from a text, kept in step with it, checked, and drawn.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use cuebrook_core::{Layer, LayerId, LayerKind, MediaId, Origin, Segment, SegmentId, SpeakerId};
use cuebrook_draw::{Drawer, Picture};
use cuebrook_storage::{NewLayer, Store};
use cuebrook_subtitles::{Fault, Line, Made, Rules, Shown, Style, check, cut, fix, speed, wrap};
use serde::{Deserialize, Serialize};

use crate::{Event, Library, Problem, Result, lock, now};

/// What the subtitles of a text chose, and what they were made from.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Options {
    rules: Rules,
    style: Style,
    /// A number for each passage of the text, that changes when the passage does.
    made: HashMap<SegmentId, u32>,
    /// What a person looked at and accepted as it is.
    /// With how much it was wrong: when that changes, the warning is back.
    accepted: Vec<(SegmentId, Fault, u64)>,
    /// They came from a file of subtitles, so each passage is one already, with the lines and the times that its author gave.
    as_is: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct WarningView {
    pub id: SegmentId,
    pub fault: Fault,
    pub value: u64,
    /// It can be solved without changing what is said.
    pub simple: bool,
}

/// The subtitles of a text, with all that the editor shows.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptionView {
    pub layer: Layer,
    /// The text they were made from.
    pub text: Layer,
    pub rules: Rules,
    pub style: Style,
    pub cues: Vec<Segment>,
    pub warnings: Vec<WarningView>,
    /// Passages of the text that changed after, where a person had worked on the subtitles.
    pub behind: usize,
    pub media_name: String,
    pub duration: u64,
    pub undo: u32,
    pub redo: u32,
}

/// The subtitles of each language of a file.
#[derive(Debug, Clone, Serialize)]
pub struct CaptionState {
    pub text: LayerId,
    pub layer: Option<LayerId>,
    pub language: String,
    pub cues: usize,
    pub warnings: usize,
}

/// A way to solve a warning.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Solution {
    pub from: u64,
    pub to: u64,
    pub text: String,
    /// Letters in a second, after it.
    pub speed: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct StyleView {
    pub id: String,
    pub name: String,
    pub style: Style,
}

pub(crate) fn rules_of(store: &Store, layer: &Layer) -> Result<Rules> {
    Ok(options(store, layer)?.rules)
}

fn options(store: &Store, layer: &Layer) -> Result<Options> {
    let text = store.layer_options(layer.id)?;
    if text == "{}" {
        return Ok(Options { rules: Rules::of(&layer.language), ..Options::default() });
    }
    serde_json::from_str(&text).map_err(|_| Problem::Unexpected("subtitles: options".into()))
}

fn keep(store: &mut Store, layer: LayerId, options: &Options) -> Result<()> {
    let text = serde_json::to_string(options).map_err(|_| Problem::Unexpected("subtitles: options".into()))?;
    Ok(store.set_layer_options(layer, &text)?)
}

/// A number for what a passage says, when, and by whom.
fn mark(one: &Segment) -> u32 {
    let mut value: u32 = 0x811C_9DC5;
    let mut add = |bytes: &[u8]| {
        for byte in bytes {
            value = (value ^ u32::from(*byte)).wrapping_mul(0x0100_0193);
        }
    };
    add(one.text.as_bytes());
    add(&one.from.to_le_bytes());
    add(&one.to.to_le_bytes());
    for word in &one.words {
        add(&word.from.to_le_bytes());
    }
    add(one.speaker.map(|id| id.to_string()).unwrap_or_default().as_bytes());
    value
}

fn marks(passages: &[Segment]) -> HashMap<SegmentId, u32> {
    passages.iter().map(|one| (one.id, mark(one))).collect()
}

fn segment(made: &Made, passages: &[Segment]) -> Segment {
    let of = &passages[made.of];
    Segment {
        words: made.words.clone(),
        source: Some(of.id),
        speaker: of.speaker,
        ..Segment::new(made.from, made.to, &made.text, Origin::Machine)
    }
}

/// The subtitles of a text, as nobody touched them.
fn fresh(passages: &[Segment], options: &Options, language: &str) -> Vec<Segment> {
    if options.as_is {
        let same = |one: &Segment| Segment {
            words: one.words.clone(),
            source: Some(one.id),
            speaker: one.speaker,
            ..Segment::new(one.from, one.to, &one.text, Origin::Machine)
        };
        return passages.iter().map(same).collect();
    }
    cut(passages, &options.rules, language).iter().map(|one| segment(one, passages)).collect()
}

fn lines(cues: &[Segment]) -> Vec<Line> {
    cues.iter().map(|one| Line { from: one.from, to: one.to, text: one.text.clone() }).collect()
}

fn is_touched(one: &Segment) -> bool {
    one.locked || one.reviewed || one.origin == Origin::Person
}

/// What changes in the subtitles so they follow a new text: what leaves, what enters, and how many stretches were left alone because a
/// person had worked there. Between the moments where the old ones and the new ones begin together, each stretch is looked at by itself.
fn follow(
    old: &[Segment],
    fresh: &[Segment],
    changed: &dyn Fn(&Segment) -> bool,
    force: bool,
) -> (Vec<SegmentId>, Vec<Segment>, usize) {
    let (mut out, mut into, mut left) = (Vec::new(), Vec::new(), 0);
    let starts: HashSet<u64> = fresh.iter().map(|one| one.from).collect();
    let mut edges: Vec<u64> = old.iter().map(|one| one.from).filter(|from| starts.contains(from)).collect();
    edges.push(u64::MAX);
    let (mut a, mut b) = (0, 0);
    for edge in edges {
        let (first_a, first_b) = (a, b);
        while a < old.len() && old[a].from < edge {
            a += 1;
        }
        while b < fresh.len() && fresh[b].from < edge {
            b += 1;
        }
        let (before, after) = (&old[first_a..a], &fresh[first_b..b]);
        let same = before.len() == after.len()
            && before
                .iter()
                .zip(after)
                .all(|(x, y)| (x.from, x.to, &x.text, x.speaker) == (y.from, y.to, &y.text, y.speaker));
        if !same && before.iter().chain(after).any(changed) {
            if !force && before.iter().any(is_touched) {
                left += 1;
            } else {
                out.extend(before.iter().map(|one| one.id));
                into.extend(after.iter().cloned());
            }
        }
    }
    (out, into, left)
}

/// The layer of subtitles of a text, when there is one.
fn captions_of(store: &Store, text: &Layer) -> Result<Option<Layer>> {
    let layers = store.layers(text.media)?;
    Ok(layers.into_iter().find(|one| one.kind == LayerKind::Subtitles && one.source == Some(text.id)))
}

/// Makes the subtitles of a text, or says which ones it already has.
pub(crate) fn make(held: &Mutex<Store>, text: LayerId, style: Option<&Style>) -> Result<LayerId> {
    let mut store = lock(held);
    let of = store.layer(text)?;
    if of.kind == LayerKind::Subtitles {
        return Ok(text);
    }
    if let Some(layer) = captions_of(&store, &of)? {
        return Ok(layer.id);
    }
    if of.kind == LayerKind::Transcript {
        store.begin_text(text)?;
    }
    let passages = store.segments(text)?;
    if passages.is_empty() {
        return Err(Problem::NoText);
    }
    let options = Options {
        rules: Rules::of(&of.language),
        style: style.map(Style::safe).unwrap_or_default(),
        made: marks(&passages),
        as_is: of.engine.is_empty() && passages.iter().all(|one| one.origin == Origin::Imported),
        ..Options::default()
    };
    let new = NewLayer {
        media: of.media,
        kind: LayerKind::Subtitles,
        language: of.language.clone(),
        source: Some(text),
        name: String::new(),
        engine: String::new(),
    };
    // Cutting a long text takes a moment, and the library is not held meanwhile.
    drop(store);
    let cues = fresh(&passages, &options, &of.language);
    let mut store = lock(held);
    let layer = store.add_layer(&new, now())?;
    store.add_segments(layer, &cues)?;
    keep(&mut store, layer, &options)?;
    drop(store);
    Ok(layer)
}

impl Library {
    /// Makes the subtitles of a text, or says which ones it already has.
    pub fn make_captions(&self, text: LayerId, style: Option<&Style>) -> Result<LayerId> {
        let layer = make(&self.store, text, style)?;
        (self.tell)(Event::Library);
        Ok(layer)
    }

    /// The state of the subtitles in each language of a file.
    pub fn caption_states(&self, media: MediaId) -> Result<Vec<CaptionState>> {
        let store = self.store();
        let mut out = Vec::new();
        for text in store.layers(media)?.into_iter().filter(|one| one.kind != LayerKind::Subtitles && one.chosen) {
            let layer = captions_of(&store, &text)?;
            let (cues, warnings) = match &layer {
                Some(layer) => {
                    let (cues, options) = (store.segments(layer.id)?, options(&store, layer)?);
                    (cues.len(), warnings(&cues, &options, &layer.language, false).len())
                }
                None => (0, 0),
            };
            out.push(CaptionState {
                text: text.id,
                layer: layer.map(|one| one.id),
                language: text.language,
                cues,
                warnings,
            });
        }
        Ok(out)
    }

    pub fn caption_view(&self, id: LayerId) -> Result<CaptionView> {
        let store = self.store();
        let layer = store.layer(id)?;
        let text = store.layer(layer.source.ok_or(Problem::NotFound)?)?;
        let options = options(&store, &layer)?;
        let cues = store.segments(id)?;
        let passages = store.segments(text.id)?;
        let media = store.one_media(layer.media)?.media;
        let (undo, redo) = store.edit_counts(id)?;
        drop(store);
        let now = marks(&passages);
        let behind = now.iter().filter(|(id, mark)| options.made.get(id) != Some(mark)).count()
            + options.made.keys().filter(|id| !now.contains_key(id)).count();
        let warnings = warnings(&cues, &options, &layer.language, true);
        Ok(CaptionView {
            layer,
            text,
            rules: options.rules,
            style: options.style,
            cues,
            warnings,
            behind,
            media_name: media.name.into(),
            duration: media.probe.duration.map_or(0, |duration| duration.0),
            undo,
            redo,
        })
    }

    /// Makes again only what a change of the text touched. Where a person worked on the subtitles, nothing changes until they ask. Says how
    /// many stretches were left alone.
    pub fn follow_text(&self, id: LayerId, force: bool) -> Result<usize> {
        let (layer, mut options, old, passages) = {
            let store = self.store();
            let layer = store.layer(id)?;
            let options = options(&store, &layer)?;
            let text = layer.source.ok_or(Problem::NotFound)?;
            (layer, options, store.segments(id)?, store.segments(text)?)
        };
        let now_there = marks(&passages);
        let changed: HashSet<_> = now_there
            .iter()
            .filter(|(id, mark)| options.made.get(id) != Some(mark))
            .map(|(id, _)| *id)
            .chain(options.made.keys().filter(|id| !now_there.contains_key(id)).copied())
            .collect();
        if changed.is_empty() {
            return Ok(0);
        }
        // A stretch is touched when it comes from a passage that changed, or is over the time of one.
        let spans: Vec<_> =
            passages.iter().filter(|one| changed.contains(&one.id)).map(|one| (one.from, one.to)).collect();
        let touched = |one: &Segment| {
            one.source.is_some_and(|id| changed.contains(&id))
                || spans.iter().any(|(from, to)| one.from < *to && one.to > *from)
        };
        let fresh = fresh(&passages, &options, &layer.language);
        let (out, into, left) = follow(&old, &fresh, &touched, force);
        let mut store = self.store();
        if !out.is_empty() || !into.is_empty() {
            store.change_text(id, "follow", &out, &into, now())?;
        }
        if left == 0 {
            options.made = now_there;
            keep(&mut store, id, &options)?;
        }
        drop(store);
        (self.tell)(Event::Text { layer: id });
        Ok(left)
    }

    /// The subtitles stay as they are, although the text changed.
    pub fn keep_captions(&self, id: LayerId) -> Result<()> {
        let mut store = self.store();
        let layer = store.layer(id)?;
        let mut options = options(&store, &layer)?;
        options.made = marks(&store.segments(layer.source.ok_or(Problem::NotFound)?)?);
        keep(&mut store, id, &options)?;
        drop(store);
        (self.tell)(Event::Text { layer: id });
        Ok(())
    }

    /// Changes the rules. `again`: makes every subtitle again with them, except the ones where a person worked.
    pub fn set_rules(&self, id: LayerId, rules: &Rules, again: bool) -> Result<()> {
        let (layer, mut options) = {
            let store = self.store();
            let layer = store.layer(id)?;
            let options = options(&store, &layer)?;
            (layer, options)
        };
        options.rules = rules.safe();
        options.as_is &= !again;
        if again {
            let (old, passages) = {
                let store = self.store();
                (store.segments(id)?, store.segments(layer.source.ok_or(Problem::NotFound)?)?)
            };
            let fresh = fresh(&passages, &options, &layer.language);
            let (out, into, left) = follow(&old, &fresh, &|_| true, false);
            if left == 0 {
                options.made = marks(&passages);
            }
            if !out.is_empty() || !into.is_empty() {
                self.store().change_text(id, "rules", &out, &into, now())?;
            }
        }
        keep(&mut self.store(), id, &options)?;
        (self.tell)(Event::Text { layer: id });
        Ok(())
    }

    /// Solves what can be solved without changing the words: these ones, or all of them. Says how many.
    pub fn fix_captions(&self, id: LayerId, only: &[(SegmentId, Fault)]) -> Result<usize> {
        let mut store = self.store();
        let layer = store.layer(id)?;
        let options = options(&store, &layer)?;
        let old = store.segments(id)?;
        let mut list = lines(&old);
        let mut count = 0;
        // Solving one can solve or make another, so it looks again after each one, and never for ever.
        for _ in 0..3 {
            let mut solved = 0;
            for warning in check(&list, &options.rules) {
                let one = (old[warning.at].id, warning.fault);
                if old[warning.at].locked
                    || options.accepted.contains(&(one.0, one.1, warning.value))
                    || !(only.is_empty() || only.contains(&one))
                {
                    continue;
                }
                if let Some(new) = fix(&list, warning, &options.rules, &layer.language) {
                    list[warning.at] = new;
                    solved += 1;
                }
            }
            count += solved;
            if solved == 0 {
                break;
            }
        }
        let (mut before, mut after) = (Vec::new(), Vec::new());
        for (one, new) in old.iter().zip(list) {
            if (one.from, one.to, &one.text) != (new.from, new.to, &new.text) {
                before.push(one.id);
                after.push(Segment { from: new.from, to: new.to, text: new.text, ..one.clone() });
            }
        }
        if !before.is_empty() {
            store.change_text(id, "fix", &before, &after, now())?;
            drop(store);
            (self.tell)(Event::Text { layer: id });
        }
        Ok(count)
    }

    /// How a warning would be solved, to show it before.
    pub fn solution(&self, id: LayerId, cue: SegmentId, fault: Fault) -> Result<Option<Solution>> {
        let store = self.store();
        let layer = store.layer(id)?;
        let options = options(&store, &layer)?;
        let list = lines(&store.segments(id)?);
        let at = store.segments(id)?.iter().position(|one| one.id == cue).ok_or(Problem::NotFound)?;
        let warning = check(&list, &options.rules).into_iter().find(|one| one.at == at && one.fault == fault);
        Ok(warning.and_then(|warning| fix(&list, warning, &options.rules, &layer.language)).map(|new| Solution {
            speed: speed(&new.text, new.to - new.from),
            from: new.from,
            to: new.to,
            text: new.text,
        }))
    }

    /// A person looked and wants it as it is. The warning leaves the list, and comes back when the subtitle changes.
    pub fn accept_caption(&self, id: LayerId, cue: SegmentId, fault: Fault) -> Result<()> {
        let mut store = self.store();
        let layer = store.layer(id)?;
        let mut options = options(&store, &layer)?;
        let cues = store.segments(id)?;
        let found = check(&lines(&cues), &options.rules);
        let value =
            found.iter().find(|one| cues[one.at].id == cue && one.fault == fault).ok_or(Problem::NotFound)?.value;
        options.accepted.retain(|one| (one.0, one.1) != (cue, fault));
        options.accepted.push((cue, fault, value));
        keep(&mut store, id, &options)?;
        drop(store);
        (self.tell)(Event::Text { layer: id });
        Ok(())
    }

    /// Changes the look of these subtitles, and of the ones of every other language of the file when it is asked.
    pub fn set_style(&self, id: LayerId, style: &Style, every: bool) -> Result<()> {
        let mut store = self.store();
        let media = store.layer(id)?.media;
        for layer in store.layers(media)? {
            if layer.kind == LayerKind::Subtitles && (layer.id == id || every) {
                let mut options = options(&store, &layer)?;
                options.style = style.safe();
                keep(&mut store, layer.id, &options)?;
            }
        }
        drop(store);
        (self.tell)(Event::Text { layer: id });
        Ok(())
    }

    pub fn styles(&self) -> Result<Vec<StyleView>> {
        let list = self.store().styles()?;
        // One that does not open, from a version that is not this one, is left out and not lost.
        let read = |(id, name, style): (String, String, String)| {
            Some(StyleView { id, name, style: serde_json::from_str(&style).ok()? })
        };
        Ok(list.into_iter().filter_map(read).collect())
    }

    pub fn save_style(&self, id: &str, name: &str, style: &Style) -> Result<()> {
        let name: String = name.trim().chars().filter(|c| !c.is_control()).take(80).collect();
        let fits = id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        if name.is_empty() || id.is_empty() || !fits {
            return Err(Problem::Refused(cuebrook_core::Refusal::NameEmpty));
        }
        let text =
            serde_json::to_string(&style.safe()).map_err(|_| Problem::Unexpected("style: not written".into()))?;
        self.change(|store, now| store.save_style(id, &name, &text, now))
    }

    pub fn remove_style(&self, id: &str) -> Result<()> {
        self.change(|store, _| store.remove_style(id))
    }

    /// The look of the subtitles of a text.
    pub(crate) fn style_for(&self, id: LayerId) -> Result<Style> {
        let store = self.store();
        let layer = store.layer(id)?;
        let of = if layer.kind == LayerKind::Subtitles { Some(layer) } else { captions_of(&store, &layer)? };
        of.map_or_else(|| Ok(Style::default()), |of| Ok(options(&store, &of)?.style))
    }

    /// The subtitles ready to be drawn, with the ones of another language under them when it is asked.
    pub(crate) fn shown(&self, id: LayerId, beside: Option<LayerId>) -> Result<(Vec<Shown>, Style, String)> {
        let store = self.store();
        let layer = store.layer(id)?;
        let options = options(&store, &layer)?;
        let speakers: HashMap<SpeakerId, _> =
            store.speakers(layer.media)?.into_iter().map(|one| (one.id, one)).collect();
        let cues = store.segments(id)?;
        let other = match beside {
            Some(beside) => {
                let text = store.layer(beside)?;
                // Its own subtitles when it has them, because their lines are already good.
                let from = captions_of(&store, &text)?.map_or(beside, |one| one.id);
                (store.segments(from)?, text.language)
            }
            None => (Vec::new(), String::new()),
        };
        drop(store);
        let shown = cues
            .iter()
            .map(|one| {
                let speaker = one.speaker.and_then(|id| speakers.get(&id));
                // What was said during most of this one goes under it. Each language is cut in its own places.
                let under: Vec<_> = other
                    .0
                    .iter()
                    .filter(|two| (one.from..one.to).contains(&two.from.midpoint(two.to)))
                    .map(|two| two.text.replace('\n', " "))
                    .collect();
                Shown {
                    from: one.from,
                    to: one.to,
                    text: one.text.clone(),
                    words: one.words.iter().map(|word| (word.text.trim().to_owned(), word.from, word.to)).collect(),
                    speaker: speaker.map(|one| one.name.clone()).unwrap_or_default(),
                    tone: speaker.map(|one| one.tone),
                    beside: (!under.is_empty()).then(|| wrap(&under.join(" "), &Rules::of(&other.1), &other.1)),
                }
            })
            .collect();
        Ok((shown, options.style, layer.language))
    }

    /// What is on screen at a moment, drawn as the final video has it. The style can be one that was not saved yet.
    pub fn draw_caption(
        &self,
        id: LayerId,
        beside: Option<LayerId>,
        style: Option<&Style>,
        at: u64,
        (width, height): (u32, u32),
    ) -> Result<Option<Picture>> {
        // While it plays, this is asked many times in a second about the same subtitles.
        let version = self.store().edit_counts(id)?;
        let key = (id, beside, version, self.moves.load(std::sync::atomic::Ordering::Relaxed));
        let mut stage = lock(&self.stage);
        if stage.as_ref().is_none_or(|stage| stage.key != key) {
            let (cues, saved, language) = self.shown(id, beside)?;
            let drawer = match stage.take() {
                Some(old) if old.language == language => old.drawer,
                _ => Drawer::new(&language, true),
            };
            *stage = Some(Stage { key, cues, style: saved, language, drawer });
        }
        let Some(Stage { cues, style: saved, drawer, .. }) = stage.as_mut() else { return Ok(None) };
        // Two at the same time: the one that began last is on top, as in a player.
        let Some(cue) = cues.iter().rev().find(|cue| (cue.from..cue.to).contains(&at)) else { return Ok(None) };
        Ok(drawer.draw(cue, style.unwrap_or(saved), at, width, height))
    }

    /// The text in a style, alone, for the choice of one.
    pub fn draw_sample(
        &self,
        text: &str,
        language: &str,
        style: &Style,
        at: u64,
        (width, height): (u32, u32),
    ) -> Option<Picture> {
        let text: String = text.chars().take(200).collect();
        let words: Vec<_> = text
            .split_whitespace()
            .zip(0_u64..)
            .map(|(word, index)| (word.to_owned(), index * 400, index * 400 + 400))
            .collect();
        let to = words.len() as u64 * 400 + 800;
        let cue = Shown { from: 0, to, text, words, tone: Some(2), ..Shown::default() };
        let mut samples = lock(&self.samples);
        if samples.as_ref().is_none_or(|(of, _)| of != language) {
            *samples = Some((language.to_owned(), Drawer::new(language, true)));
        }
        samples.as_mut().and_then(|(_, drawer)| drawer.draw(&cue, style, at, width, height))
    }

    /// The fonts of this computer that a style can use.
    pub fn font_families(&self) -> Vec<String> {
        Drawer::new("en", true).families()
    }
}

/// What the preview needs, ready for the next picture.
pub(crate) struct Stage {
    key: (LayerId, Option<LayerId>, (u32, u32), u64),
    cues: Vec<Shown>,
    style: Style,
    language: String,
    drawer: Drawer,
}

fn warnings(cues: &[Segment], options: &Options, language: &str, simple: bool) -> Vec<WarningView> {
    let list = lines(cues);
    check(&list, &options.rules)
        .into_iter()
        .filter(|one| !options.accepted.contains(&(cues[one.at].id, one.fault, one.value)))
        .map(|one| WarningView {
            id: cues[one.at].id,
            fault: one.fault,
            value: one.value,
            simple: simple && !cues[one.at].locked && fix(&list, one, &options.rules, language).is_some(),
        })
        .collect()
}
