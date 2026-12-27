use std::collections::HashMap;

use cuebrook_core::{LayerId, LayerKind, Origin, Segment, SegmentId, SpeakerId, edit};
use serde::Deserialize;

use crate::{Event, Library, Problem, Result, now};

/// What a person does to a text. Each one is a step that can be undone.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "kebab-case", rename_all_fields = "camelCase", tag = "what")]
pub enum Change {
    Write {
        id: SegmentId,
        text: String,
    },
    /// Before this letter.
    Split {
        id: SegmentId,
        at: usize,
    },
    Join {
        ids: Vec<SegmentId>,
    },
    Time {
        id: SegmentId,
        from: u64,
        to: u64,
    },
    Insert {
        from: u64,
        to: u64,
        text: String,
        #[serde(default)]
        source: Option<SegmentId>,
    },
    Remove {
        ids: Vec<SegmentId>,
    },
    Mark {
        ids: Vec<SegmentId>,
        #[serde(default)]
        reviewed: Option<bool>,
        #[serde(default)]
        locked: Option<bool>,
        #[serde(default)]
        favorite: Option<bool>,
    },
    Note {
        id: SegmentId,
        note: String,
    },
    Speaker {
        ids: Vec<SegmentId>,
        speaker: Option<SpeakerId>,
    },
    /// The original changed, and the translation is still right.
    Keep {
        ids: Vec<SegmentId>,
    },
    /// Many texts at once, as one step.
    WriteAll {
        texts: Vec<(SegmentId, String)>,
    },
}

/// Letters in one segment. More than this is not a passage of speech.
const LONGEST: usize = 20_000;

fn clean(text: &str) -> Result<&str> {
    if text.chars().count() > LONGEST || text.chars().any(|c| c.is_control() && c != '\n') {
        return Err(Problem::Unexpected("text: not accepted".into()));
    }
    Ok(text)
}

impl Library {
    /// Changes a text. What cannot be done is refused whole, and nothing changes.
    pub fn change_text(&self, layer: LayerId, change: &Change) -> Result<()> {
        let mut store = self.store();
        let all: HashMap<_, _> = store.segments(layer)?.into_iter().map(|one| (one.id, one)).collect();
        let one = |id: &SegmentId| all.get(id).ok_or(Problem::NotFound);
        let many = |ids: &[SegmentId]| -> Result<Vec<Segment>> {
            let mut list = ids.iter().map(|id| one(id).cloned()).collect::<Result<Vec<_>>>()?;
            list.sort_by_key(|one| (one.from, one.to, one.id));
            list.dedup_by_key(|one| one.id);
            if list.is_empty() { Err(Problem::NotFound) } else { Ok(list) }
        };
        let refused = || Problem::Unexpected("text: not possible".into());
        let changed = |ids: &[SegmentId], work: &dyn Fn(&mut Segment)| -> Result<_> {
            let before = many(ids)?;
            let mut after = before.clone();
            after.iter_mut().for_each(work);
            Ok((before, after))
        };
        let (what, before, mut after) = match change {
            Change::Write { id, text } => {
                let old = one(id)?.clone();
                let new = edit::write(&old, clean(text)?);
                ("write", vec![old], vec![new])
            }
            Change::WriteAll { texts } => {
                let ids: Vec<_> = texts.iter().map(|(id, _)| *id).collect();
                let texts: HashMap<_, _> =
                    texts.iter().map(|(id, text)| Ok((*id, clean(text)?))).collect::<Result<_>>()?;
                let before = many(&ids)?;
                let after = before.iter().map(|old| edit::write(old, texts[&old.id])).collect();
                ("replace", before, after)
            }
            Change::Split { id, at } => {
                let old = one(id)?.clone();
                let new = edit::split(&old, *at).ok_or_else(refused)?;
                ("split", vec![old], new.to_vec())
            }
            Change::Join { ids } => {
                let before = many(ids)?;
                let new = edit::join(&before).ok_or_else(refused)?;
                ("join", before, vec![new])
            }
            Change::Time { id, from, to } => {
                let old = one(id)?.clone();
                let new = edit::retime(&old, *from, *to).ok_or_else(refused)?;
                ("time", vec![old], vec![new])
            }
            Change::Insert { from, to, text, source } => {
                if from >= to {
                    return Err(refused());
                }
                let source_text = match (source, store.layer(layer)?.source) {
                    (Some(id), Some(layer)) => {
                        let found = store.segments(layer)?.into_iter().find(|one| one.id == *id);
                        Some(found.ok_or(Problem::NotFound)?.text)
                    }
                    _ => None,
                };
                let new =
                    Segment { source: *source, source_text, ..Segment::new(*from, *to, clean(text)?, Origin::Person) };
                ("insert", Vec::new(), vec![new])
            }
            Change::Remove { ids } => ("remove", many(ids)?, Vec::new()),
            Change::Mark { ids, reviewed, locked, favorite } => {
                let (before, after) = changed(ids, &|one| {
                    one.reviewed = reviewed.unwrap_or(one.reviewed);
                    one.locked = locked.unwrap_or(one.locked);
                    one.favorite = favorite.unwrap_or(one.favorite);
                })?;
                ("mark", before, after)
            }
            Change::Note { id, note } => {
                let note = clean(note)?.trim();
                let (before, after) = changed(&[*id], &|one| note.clone_into(&mut one.note))?;
                ("note", before, after)
            }
            Change::Speaker { ids, speaker } => {
                let (before, after) = changed(ids, &|one| one.speaker = *speaker)?;
                ("speaker", before, after)
            }
            Change::Keep { ids } => {
                let source = store.layer(layer)?.source.ok_or_else(refused)?;
                let texts: HashMap<_, _> = store.segments(source)?.into_iter().map(|one| (one.id, one.text)).collect();
                let (before, after) = changed(ids, &|one| {
                    if let Some(text) = one.source.and_then(|id| texts.get(&id)) {
                        one.source_text = Some(text.clone());
                    }
                })?;
                ("keep", before, after)
            }
        };
        // A subtitle that was cut or joined has other lines. When a person wrote it, the lines are theirs.
        if matches!(change, Change::Split { .. } | Change::Join { .. } | Change::WriteAll { .. }) {
            let of = store.layer(layer)?;
            if of.kind == LayerKind::Subtitles {
                let rules = crate::captions::rules_of(&store, &of)?;
                for one in &mut after {
                    one.text = cuebrook_subtitles::wrap(&one.text, &rules, &of.language);
                }
            }
        }
        // Nothing to undo when nothing changed.
        if before != after {
            let ids: Vec<_> = before.iter().map(|one| one.id).collect();
            store.change_text(layer, what, &ids, &after, now())?;
            drop(store);
            (self.tell)(Event::Text { layer });
        }
        Ok(())
    }

    /// Undoes the last change, or does again the last one that was undone. Says which one it was.
    pub fn undo_text(&self, layer: LayerId, redo: bool) -> Result<Option<String>> {
        let what = self.store().undo_text(layer, redo)?;
        if what.is_some() {
            (self.tell)(Event::Text { layer });
        }
        Ok(what)
    }

    pub fn choose_layer(&self, layer: LayerId) -> Result<()> {
        self.change(|store, _| store.choose_layer(layer))
    }

    pub fn rename_layer(&self, layer: LayerId, name: &str) -> Result<()> {
        let name: String = clean(name)?.trim().chars().take(120).collect();
        self.change(|store, _| store.rename_layer(layer, &name))
    }

    /// Removes a version of a translation. The transcript that others were made from stays.
    pub fn remove_layer(&self, layer: LayerId) -> Result<()> {
        if self.store().layer(layer)?.kind == LayerKind::Transcript {
            return Err(Problem::Unexpected("text: the transcript stays".into()));
        }
        self.change(|store, _| store.remove_layer(layer))
    }
}
