//! Who speaks in a recording. The program says when each voice is heard, and here the voices become people of the text.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use cuebrook_core::{
    Layer, LayerId, LayerKind, MediaId, ProjectId, Role, Segment, Speaker, SpeakerId, TaskId, TimeMap, Together, Turn,
    voices,
};
use cuebrook_storage::{NewTask, Store, Task, TaskKind};
use cuebrook_voice::{People, SAME, Search, Voices, alike};
use serde::{Deserialize, Serialize};

use crate::editor::TONES;
use crate::queue::Runner;
use crate::{Event, Library, Note, Problem, Result, lock, now};

/// The model of the catalogue that tells one voice from another.
pub(crate) const EARS: &str = "titanet-small";

/// What finds who speaks.
pub struct Ears {
    pub voices: Voices,
    pub model: PathBuf,
}

/// How to look for the people of a recording.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoicesAsk {
    /// Without it, they are counted.
    #[serde(default)]
    pub people: Option<usize>,
    /// What to call someone without a name, in the language of who asks. A number comes after it.
    pub name: String,
    /// Says who interviews and who is interviewed.
    #[serde(default)]
    pub roles: bool,
    /// Keeps what tells each voice from the others, to know them in the other files of the project.
    #[serde(default)]
    pub remember: bool,
    /// A plugin that tells voices apart, in the place of the model of the app.
    #[serde(default)]
    pub plugin: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoicesView {
    /// Who speaks when, as it was heard.
    pub turns: Vec<Turn>,
    pub together: Vec<Together>,
    pub changes: usize,
    /// How many voices of this project are kept to be known again.
    pub remembered: usize,
    /// The model that tells voices apart is in this computer.
    pub ready: bool,
}

impl Runner {
    pub(crate) fn voices(&self, task: &Task, cancel: &AtomicBool) -> Result<()> {
        let layer = task.layer.ok_or(Problem::NotFound)?;
        let ask: VoicesAsk =
            serde_json::from_str(&task.options).map_err(|_| Problem::Unexpected("task: options".into()))?;
        let ears = ask.plugin.is_none().then(|| self.engines.ears()).transpose()?;
        let entry = lock(&self.store).one_media(task.media)?;
        let audio = self.sound(task);
        let (heard, map) = self.sound_of(task.id, &entry, cancel)?;
        self.tools.raw_sound(&heard, &audio, cancel)?;
        let total = fs::metadata(&audio)?.len() / 32;
        self.find_voices(ears.as_ref(), layer, (&audio, map.as_ref()), &ask, cancel, &mut |percent| {
            (self.tell)(Event::Transcribing { task: task.id, done: total * u64::from(percent) / 100, total });
        })
    }

    pub(crate) fn find_voices(
        &self,
        ears: Option<&Ears>,
        layer: LayerId,
        (audio, map): (&Path, Option<&TimeMap>),
        ask: &VoicesAsk,
        cancel: &AtomicBool,
        told: &mut dyn FnMut(u8),
    ) -> Result<()> {
        let start = Instant::now();
        // Turned on once, it is for every file of the project, until its voices are forgotten.
        let kept = {
            let store = lock(&self.store);
            let project = store.one_media(store.layer(layer)?.media)?.media.project;
            !store.signatures(project)?.is_empty()
        };
        let ask = &VoicesAsk { remember: ask.remember || kept, ..ask.clone() };
        let mut found = match (&ask.plugin, ears) {
            (Some(plugin), _) => self.engines.extensions()?.people(plugin, audio, ask.people, cancel, told)?,
            (None, None) => return Err(Problem::ModelMissing),
            (None, Some(ears)) => {
                let search = Search {
                    audio,
                    voices: &ears.model,
                    people: ask.people,
                    signatures: ask.remember,
                    threads: self.threads(),
                };
                ears.voices.people(&search, cancel, told)?
            }
        };
        if let Some(map) = map {
            for turn in &mut found.turns {
                (turn.from, turn.to) = (map.original(turn.from), map.original_end(turn.to));
            }
            found.turns.retain(|turn| turn.from < turn.to);
        }
        let people = found.count();
        let touched = put_people(&mut lock(&self.store), layer, &found, ask)?;
        for layer in touched {
            (self.tell)(Event::Text { layer });
        }
        (self.tell)(Event::Library);
        self.journal.write(Note::PeopleFound { people, took: start.elapsed().as_secs() });
        Ok(())
    }
}

/// Turns the voices into people of the text, and gives each passage to who says it. It is one change, that can be undone. Says which
/// texts changed.
fn put_people(store: &mut Store, layer: LayerId, found: &People, ask: &VoicesAsk) -> Result<Vec<LayerId>> {
    let of = store.layer(layer)?;
    let text = store.segments(layer)?;
    let there = store.speakers(of.media)?;
    let turns: Vec<_> = found.turns.iter().map(|turn| (turn.from, turn.to, turn.who)).collect();
    // Someone who was removed can still be in a text that was undone, and is nobody.
    let named: Vec<_> =
        text.iter().filter(|one| there.iter().any(|who| Some(who.id) == one.speaker)).cloned().collect();
    let mut people = voices::same_people(&named, &turns, found.count());
    let mut tones: HashSet<_> = there.iter().map(|one| one.tone).collect();
    let mut names: HashSet<_> = there.iter().map(|one| one.name.clone()).collect();
    let known = if ask.remember {
        let project = store.one_media(of.media)?.media.project;
        store.signatures(project)?.into_iter().filter(|one| one.media != of.media).collect()
    } else {
        Vec::new()
    };
    let mut met: HashSet<SpeakerId> = HashSet::new();
    let mut fresh = Vec::new();
    for (who, place) in people.iter_mut().enumerate().filter(|(_, place)| place.is_none()) {
        let signature = found.signatures.get(who).and_then(Option::as_deref);
        let friend = signature.and_then(|mine| {
            let near = known.iter().filter(|one| !met.contains(&one.speaker.id));
            let near = near.map(|one| (alike(mine, &one.signature), one)).filter(|(how, _)| *how >= SAME);
            near.max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, one)| &one.speaker)
        });
        let free = |tone: &u8| !tones.contains(tone);
        let tone = friend.map(|one| one.tone).filter(free).or_else(|| (1..=TONES).find(free));
        let name = friend.map_or_else(
            || {
                let mut numbers = (1..).map(|number| format!("{} {number}", ask.name.trim()));
                numbers.find(|name| !names.contains(name)).unwrap_or_default()
            },
            |one| one.name.clone(),
        );
        let role = friend.map_or(Role::Participant, |one| one.role);
        let tone = tone.unwrap_or_else(|| u8::try_from(who % usize::from(TONES)).unwrap_or(0) + 1);
        let speaker = Speaker { id: SpeakerId::new(), name, role, tone };
        met.extend(friend.map(|one| one.id));
        tones.insert(tone);
        names.insert(speaker.name.clone());
        *place = Some(speaker.id);
        fresh.push((speaker, friend.is_some()));
    }
    let turns: Vec<_> = found
        .turns
        .iter()
        .filter_map(|turn| Some(Turn { from: turn.from, to: turn.to, speaker: people[turn.who]? }))
        .collect();
    let changed = voices::by_person(&text, &turns);
    let before: Vec<_> = changed.iter().map(|(old, _)| old.id).collect();
    let after: Vec<_> = changed.into_iter().flat_map(|(_, new)| new).collect();
    if ask.roles {
        let mut all: HashMap<_, _> = text.into_iter().map(|one| (one.id, one)).collect();
        all.extend(after.iter().map(|one| (one.id, one.clone())));
        let mut all: Vec<_> = all.into_values().collect();
        all.sort_by_key(|one| (one.from, one.to, one.id));
        let roles = voices::roles(&all);
        // Who already had a name has the role that a person gave.
        for (speaker, _) in fresh.iter_mut().filter(|(_, met)| !met) {
            speaker.role = roles.get(&speaker.id).copied().unwrap_or(speaker.role);
        }
    }
    for (speaker, _) in &fresh {
        store.save_speaker(of.media, speaker, now())?;
    }
    store.set_turns(of.media, &turns)?;
    for (who, speaker) in people.iter().enumerate() {
        let signature = found.signatures.get(who).and_then(Option::as_ref);
        if let (Some(speaker), Some(signature)) = (speaker, signature) {
            store.set_signature(*speaker, signature)?;
        }
    }
    let mut touched = Vec::new();
    if !before.is_empty() {
        store.change_text(layer, "voices", &before, &after, now())?;
        touched.push(layer);
    }
    touched.extend(carry(store, &of)?);
    Ok(touched)
}

/// Takes the people of a transcript to its translations. Says which ones changed.
fn carry(store: &mut Store, of: &Layer) -> Result<Vec<LayerId>> {
    let who: HashMap<_, _> = store.segments(of.id)?.into_iter().map(|one| (one.id, one.speaker)).collect();
    let mut touched = Vec::new();
    for layer in store.layers(of.media)? {
        if layer.source != Some(of.id) || layer.kind == LayerKind::Subtitles {
            continue;
        }
        let mut after = Vec::new();
        for one in store.segments(layer.id)? {
            let Some(speaker) = one.source.and_then(|id| who.get(&id)) else { continue };
            if *speaker != one.speaker {
                after.push(Segment { speaker: *speaker, ..one });
            }
        }
        if !after.is_empty() {
            let before: Vec<_> = after.iter().map(|one| one.id).collect();
            store.change_text(layer.id, "speaker", &before, &after, now())?;
            touched.push(layer.id);
        }
    }
    Ok(touched)
}

impl Library {
    /// Looks for who speaks in a file that already has a text.
    pub fn find_speakers(&self, layer: LayerId, ask: &VoicesAsk) -> Result<TaskId> {
        let name = ask.name.trim();
        if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
            return Err(Problem::Refused(cuebrook_core::Refusal::NameEmpty));
        }
        let of = self.store().layer(layer)?;
        if of.kind != LayerKind::Transcript || self.store().segments(layer)?.is_empty() {
            return Err(Problem::NoText);
        }
        let options = serde_json::to_string(ask).map_err(|_| Problem::Unexpected("task: options".into()))?;
        // Before what waits: a person is in front of the screen.
        let task = NewTask {
            kind: TaskKind::Voices,
            layer: None,
            into: Some(layer),
            ..NewTask::transcription(of.media, &options, None, 1_000)
        };
        let id = self.store().add_tasks(&[task], now())?.first().copied().ok_or(Problem::SoundNotReady)?;
        self.tasks_changed();
        Ok(id)
    }

    /// What is known of the voices of a file. `ready` is said by who has the models.
    pub fn voices_view(&self, media: MediaId, ready: bool) -> Result<VoicesView> {
        let store = self.store();
        let turns = store.turns(media)?;
        let project = store.one_media(media)?.media.project;
        Ok(VoicesView {
            together: voices::together(&turns),
            changes: voices::changes(&turns),
            remembered: store.signatures(project)?.len(),
            turns,
            ready,
        })
    }

    /// Forgets the voices of a project. The names and the texts stay.
    pub fn forget_voices(&self, project: ProjectId) -> Result<()> {
        self.change(|store, _| store.forget_signatures(project).map(|_| ()))
    }
}

#[cfg(test)]
mod tests {
    use cuebrook_core::{Millis, Moment, Name, Origin, Passage, Word};
    use cuebrook_storage::{NewLayer, NewProject};
    use cuebrook_voice::Said;

    use super::*;

    struct Here {
        _dir: tempfile::TempDir,
        store: Store,
        project: ProjectId,
    }

    fn here() -> Here {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path()).unwrap();
        let new = NewProject { name: Name::new("Rio").unwrap(), folder: None };
        let project = store.create_project(&new, Moment(1)).unwrap();
        Here { _dir: dir, store, project }
    }

    impl Here {
        /// A file where each word takes half a second.
        fn file(&mut self, text: &[&str]) -> (MediaId, LayerId) {
            let probe = cuebrook_core::Probe {
                container: "mov".into(),
                duration: Some(Millis(60_000)),
                audio: Vec::new(),
                video: None,
                protected: false,
            };
            let new = cuebrook_storage::NewMedia {
                name: Name::new("File").unwrap(),
                path: "/file".into(),
                size: 1,
                modified: Moment(1),
                signature: cuebrook_core::Signature(MediaId::new().to_string()),
                format: cuebrook_core::Format::Mp4,
                probe,
                stream: None,
            };
            let media = self.store.add_media(self.project, &[new], Moment(1)).unwrap()[0];
            let layer = NewLayer {
                media,
                kind: LayerKind::Transcript,
                language: "en".into(),
                source: None,
                name: String::new(),
                engine: String::new(),
            };
            let layer = self.store.add_layer(&layer, Moment(1)).unwrap();
            let mut at = 0;
            for line in text {
                let words: Vec<_> = line
                    .split(' ')
                    .map(|word| {
                        at += 500;
                        Word { text: format!(" {word}"), from: at - 500, to: at - 50, confidence: 0.9 }
                    })
                    .collect();
                let (from, to) = (words[0].from, words[words.len() - 1].to);
                let passage = Passage { from, to, text: (*line).to_owned(), silence: 0.0, words, language: None };
                self.store.save_passage(layer, &passage).unwrap();
            }
            self.store.begin_text(layer).unwrap();
            (media, layer)
        }

        fn said(&self, media: MediaId, layer: LayerId) -> Vec<(String, String)> {
            let people = self.store.speakers(media).unwrap();
            let name = |id| people.iter().find(|one| Some(one.id) == id).map_or("", |one| &one.name).to_owned();
            self.store.segments(layer).unwrap().into_iter().map(|one| (name(one.speaker), one.text)).collect()
        }
    }

    fn ask() -> VoicesAsk {
        VoicesAsk { people: None, name: "Falante".into(), roles: true, remember: false, plugin: None }
    }

    fn people(turns: &[(u64, u64, usize)], signatures: &[&[f32]]) -> People {
        People {
            turns: turns.iter().map(|(from, to, who)| Said { from: *from, to: *to, who: *who }).collect(),
            signatures: signatures.iter().map(|one| Some(one.to_vec())).collect(),
        }
    }

    fn pairs(list: &[(String, String)]) -> Vec<(&str, &str)> {
        list.iter().map(|(name, text)| (name.as_str(), text.as_str())).collect()
    }

    #[test]
    fn voices_become_people_as_one_change_and_a_name_stays_the_second_time() {
        let mut here = here();
        let (media, layer) = here.file(&["when did it rise? in april", "nobody told us", "who knew? the mayor"]);
        let found = people(&[(0, 1_950, 0), (2_000, 4_500, 1), (4_500, 5_450, 0), (5_500, 6_500, 1)], &[]);
        assert_eq!(put_people(&mut here.store, layer, &found, &ask()).unwrap(), [layer]);
        let first = here.said(media, layer);
        assert_eq!(
            pairs(&first),
            [
                ("Falante 1", "when did it rise?"),
                ("Falante 2", "in april"),
                ("Falante 2", "nobody told us"),
                ("Falante 1", "who knew?"),
                ("Falante 2", "the mayor"),
            ]
        );
        let who = here.store.speakers(media).unwrap();
        assert_eq!((who[0].role, who[1].role), (Role::Interviewer, Role::Interviewee));
        assert_eq!((who[0].tone, who[1].tone, here.store.turns(media).unwrap().len()), (1, 2, 4));

        // A person gives a name, and the voices are looked for again, in another order and with one more.
        let ana = Speaker { name: "Ana".into(), role: Role::Host, tone: 5, ..who[0].clone() };
        here.store.save_speaker(media, &ana, Moment(2)).unwrap();
        let again = people(&[(0, 1_950, 1), (2_000, 4_500, 0), (4_500, 5_450, 1), (5_500, 6_500, 2)], &[]);
        put_people(&mut here.store, layer, &again, &ask()).unwrap();
        let second = here.said(media, layer);
        assert_eq!(
            (second[0].0.as_str(), second[1].0.as_str(), second[4].0.as_str()),
            ("Ana", "Falante 2", "Falante 1")
        );
        assert_eq!(here.store.speakers(media).unwrap()[0].role, Role::Host);

        // Each time is one step back, to what was heard.
        here.store.undo_text(layer, false).unwrap();
        here.store.undo_text(layer, false).unwrap();
        let start = here.said(media, layer);
        assert_eq!(pairs(&start)[0], ("", "when did it rise? in april"));
        assert_eq!(start.len(), 3);
    }

    #[test]
    fn a_voice_is_known_in_another_file_only_when_that_was_asked() {
        let mut here = here();
        let (first, layer) = here.file(&["one two", "three four"]);
        let turns = [(0, 1_000, 0), (1_000, 2_000, 1)];
        let voices: [&[f32]; 2] = [&[1.0, 0.0, 0.1], &[0.0, 1.0, 0.0]];
        let remember = VoicesAsk { remember: true, ..ask() };
        put_people(&mut here.store, layer, &people(&turns, &voices), &remember).unwrap();
        let ana = here.store.speakers(first).unwrap()[0].clone();
        let ana = Speaker { name: "Ana".into(), role: Role::Host, tone: 4, ..ana };
        here.store.save_speaker(first, &ana, Moment(2)).unwrap();

        // The same voice, a little different, comes second here. The other one was never heard.
        let (second, layer) = here.file(&["five six", "seven eight"]);
        let voices: [&[f32]; 2] = [&[0.0, 0.1, 1.0], &[0.9, 0.1, 0.1]];
        put_people(&mut here.store, layer, &people(&turns, &voices), &remember).unwrap();
        let who = here.store.speakers(second).unwrap();
        let ana = who.iter().find(|one| one.name == "Ana").unwrap();
        assert_eq!((who.len(), ana.role, ana.tone), (2, Role::Host, 4));
        assert_eq!(here.said(second, layer)[1].0, "Ana");
        assert_eq!(here.store.signatures(here.project).unwrap().len(), 4);

        let (third, layer) = here.file(&["nine ten", "again now"]);
        put_people(&mut here.store, layer, &people(&turns, &[]), &ask()).unwrap();
        assert!(here.store.speakers(third).unwrap().iter().all(|one| one.name != "Ana"));
        let pack = here.store.pack(here.project).unwrap();
        assert!(!serde_json::to_string(&pack).unwrap().contains("signature\":\"["), "a voice never leaves in a file");
        assert_eq!(pack.tables["turns"].len(), 6);
        assert_eq!(here.store.forget_signatures(here.project).unwrap(), 4);
        assert!(here.store.signatures(here.project).unwrap().is_empty());
    }

    #[test]
    fn the_translation_has_the_same_people() {
        let mut here = here();
        let (media, layer) = here.file(&["one two", "three four"]);
        let source = here.store.segments(layer).unwrap();
        let new = NewLayer {
            media,
            kind: LayerKind::Translation,
            language: "pt-BR".into(),
            source: Some(layer),
            name: String::new(),
            engine: String::new(),
        };
        let other = here.store.add_layer(&new, Moment(1)).unwrap();
        let lines: Vec<_> = source
            .iter()
            .map(|one| Segment { source: Some(one.id), ..Segment::new(one.from, one.to, "texto", Origin::Machine) })
            .collect();
        here.store.add_segments(other, &lines).unwrap();
        let found = people(&[(0, 1_000, 0), (1_000, 2_000, 1)], &[]);
        assert_eq!(put_people(&mut here.store, layer, &found, &ask()).unwrap(), [layer, other]);
        let said = here.said(media, other);
        assert_eq!((said[0].0.as_str(), said[1].0.as_str()), ("Falante 1", "Falante 2"));
    }
}
