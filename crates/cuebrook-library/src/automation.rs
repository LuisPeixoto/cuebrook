//! What other programs can ask by the local API, and the folder where every new file is transcribed.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use cuebrook_api::{Answer, Ask};
use cuebrook_core::{Format, LayerKind, MediaId, ProjectId, TaskId, Treatment, language_name};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Export, FileFormat, Library, Options, Problem, Result, SoundChoice, TranslateAsk, VoicesAsk};

/// What a transcription asked by another program can say.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewWork {
    file: PathBuf,
    #[serde(default)]
    project: Option<ProjectId>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    translate: Vec<String>,
    #[serde(default)]
    speakers: bool,
    #[serde(default)]
    names: String,
}

/// What the app would choose, for what who asks did not say.
#[derive(Debug, Clone, Default)]
pub struct Usual {
    pub model: String,
    pub translator: String,
    /// The name of the project for what comes with none.
    pub project: String,
    /// What to call someone without a name.
    pub person: String,
}

/// The folder that is watched, and what to do with what arrives.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WatchPlan {
    pub on: bool,
    pub folder: Option<PathBuf>,
    pub project: Option<ProjectId>,
    pub language: Option<String>,
    pub translate: Vec<String>,
    pub speakers: bool,
    /// What to do with the sound before it is heard. The original stays as it is.
    pub treatment: Option<Treatment>,
}

/// What is known of the files of the watched folder.
#[derive(Default)]
pub struct Watched {
    /// Name, size and date of the ones that were already taken, or that were there before.
    known: HashSet<(PathBuf, u64, i64)>,
    /// The size of the new ones the last time. A file that is still growing is still being copied.
    growing: HashMap<PathBuf, (u64, i64)>,
    folder: Option<PathBuf>,
}

fn problem(error: &Problem) -> Answer {
    let status = match error {
        Problem::NotFound | Problem::FileMissing => 404,
        Problem::NoText | Problem::SoundNotReady => 409,
        Problem::Refused(_) | Problem::NoSound | Problem::SameLanguage | Problem::ModelMissing => 400,
        _ => 500,
    };
    Answer::bad(status, &error.code())
}

impl Library {
    /// Answers another program. It can read, and start a transcription. It never erases, and never sends anything to a service.
    pub fn api(&self, ask: &Ask, usual: &Usual) -> Answer {
        let path: Vec<_> = ask.path.iter().map(String::as_str).collect();
        let answer = match (ask.method.as_str(), path.as_slice()) {
            ("GET", ["v1"]) => Ok(json!({ "name": "Cuebrook", "version": env!("CARGO_PKG_VERSION") })),
            ("GET", ["v1", "projects"]) => self.api_projects(),
            ("GET", ["v1", "projects", id]) => self.with(id, |id| self.api_project(id)),
            ("GET", ["v1", "projects", id, "subtitles"]) => self.with(id, |id| self.api_subtitles(id, ask)),
            ("GET", ["v1", "tasks"]) => self.task_views().map(|list| list.iter().map(task).collect()),
            ("GET", ["v1", "tasks", id]) => self.with(id, |id: TaskId| {
                let views = self.task_views()?;
                views.iter().find(|one| one.task.id == id).map(task).ok_or(Problem::NotFound)
            }),
            ("POST", ["v1", "transcriptions"]) => {
                return match serde_json::from_value(ask.body.clone()) {
                    Ok(work) => self
                        .api_transcribe(work, usual)
                        .map_or_else(|error| problem(&error), |body| Answer { status: 202, body }),
                    Err(error) => {
                        Answer { status: 400, body: json!({ "error": "bad-request", "detail": error.to_string() }) }
                    }
                };
            }
            _ => return Answer::bad(404, "not-found"),
        };
        answer.map_or_else(|error| problem(&error), Answer::good)
    }

    fn with<T: std::str::FromStr>(&self, id: &str, work: impl FnOnce(T) -> Result<Value>) -> Result<Value> {
        work(id.parse().map_err(|_| Problem::NotFound)?)
    }

    fn api_projects(&self) -> Result<Value> {
        let list = self.store().projects()?;
        Ok(list
            .iter()
            .filter(|one| one.project.shelf == cuebrook_core::Shelf::Active)
            .map(|one| json!({ "id": one.project.id, "name": one.project.name, "files": one.media, "duration": one.duration }))
            .collect())
    }

    fn api_project(&self, id: ProjectId) -> Result<Value> {
        let store = self.store();
        let project = store.project(id)?;
        let mut files = Vec::new();
        for entry in store.media(id)? {
            let layers = store.layers(entry.media.id)?;
            let texts: Vec<_> = layers
                .iter()
                .filter(|one| one.chosen && one.kind != LayerKind::Subtitles)
                .map(|one| json!({ "kind": one.kind, "language": one.language }))
                .collect();
            files.push(json!({ "id": entry.media.id, "name": entry.media.name, "duration": entry.media.probe.duration, "texts": texts }));
        }
        Ok(json!({ "id": id, "name": project.name, "files": files }))
    }

    /// `lang` is the language, `format` is `srt` when nobody says, and `file` is one of the project.
    fn api_subtitles(&self, id: ProjectId, ask: &Ask) -> Result<Value> {
        let format: FileFormat = serde_json::from_value(json!(ask.get("format").unwrap_or("srt")))
            .ok()
            .filter(|format: &FileFormat| format.is_text())
            .ok_or(Problem::NotFound)?;
        let only: Option<MediaId> =
            ask.get("file").map(|text| text.parse().map_err(|_| Problem::NotFound)).transpose()?;
        let language = ask.get("lang");
        let found = {
            let store = self.store();
            store.project(id)?;
            let mut found = Vec::new();
            for entry in store.media(id)?.into_iter().filter(|one| only.is_none_or(|only| only == one.media.id)) {
                let layers = store.layers(entry.media.id)?.into_iter();
                let mut layers = layers.filter(|one| one.chosen && one.kind != LayerKind::Subtitles);
                let layer = match language {
                    Some(language) => layers.find(|one| one.language == language),
                    None => layers.find(|one| one.kind == LayerKind::Transcript),
                };
                found.extend(layer.map(|layer| (entry.media.id, entry.media.name, layer)));
            }
            found
        };
        let mut files = Vec::new();
        for (media, name, layer) in found {
            let export: Export = serde_json::from_value(
                json!({ "layer": layer.id, "format": format, "speakers": ask.get("speakers") == Some("true") }),
            )
            .map_err(|_| Problem::Unexpected("api: export".into()))?;
            files.push(
                json!({ "file": media, "name": name, "language": layer.language, "text": self.text_of(&export)? }),
            );
        }
        if files.is_empty() { Err(Problem::NoText) } else { Ok(json!({ "format": format, "files": files })) }
    }

    fn api_transcribe(&self, work: NewWork, usual: &Usual) -> Result<Value> {
        if !work.file.is_absolute() || !work.file.is_file() {
            return Err(Problem::FileMissing);
        }
        if work.translate.iter().chain(&work.language).any(|code| language_name(code).is_none())
            || work.names.len() > 600
        {
            return Err(Problem::Refused(cuebrook_core::Refusal::InvalidId));
        }
        // A plugin can send the sound to someone, and here there is nobody to ask before.
        if work.model.as_deref().is_some_and(|model| crate::plugins::plugin_of(model).is_some()) {
            return Err(Problem::ModelMissing);
        }
        let project = match work.project {
            Some(id) => self.store().project(id)?.id,
            None => self.usual_project(&usual.project)?,
        };
        let how = How {
            model: work.model.unwrap_or_else(|| usual.model.clone()),
            language: work.language,
            translate: work.translate,
            speakers: work.speakers,
            names: work.names,
            treatment: None,
        };
        let media = self.bring_file(project, &work.file)?;
        let tasks = self.start(media, &how, usual)?;
        Ok(json!({ "project": project, "file": media, "tasks": tasks }))
    }

    /// The project where things go when nobody says which one. It is made the first time.
    fn usual_project(&self, name: &str) -> Result<ProjectId> {
        let there = self.store().projects()?.into_iter().map(|one| one.project);
        let there = there.filter(|one| one.shelf == cuebrook_core::Shelf::Active).find(|one| one.name.as_str() == name);
        if let Some(project) = there {
            return Ok(project.id);
        }
        let new = cuebrook_storage::NewProject {
            name: cuebrook_core::Name::new(name).map_err(Problem::Refused)?,
            folder: None,
        };
        self.change(|store, now| store.create_project(&new, now))
    }

    fn start(&self, media: MediaId, how: &How, usual: &Usual) -> Result<Vec<TaskId>> {
        // Nor does the sound go through a plugin, for the same reason.
        let treatment = how.treatment.clone().map(|one| Treatment { plugin: None, ..one });
        if let Some(treatment) = treatment.filter(|one| !one.is_nothing()) {
            self.choose_sound(media, SoundChoice { treatment, before_text: true })?;
        }
        let voices = how.speakers.then(|| VoicesAsk {
            people: None,
            name: usual.person.clone(),
            roles: true,
            remember: false,
            plugin: None,
        });
        let options = Options {
            model: how.model.clone(),
            service: None,
            language: how.language.clone(),
            prompt: how.names.clone(),
            beam: 5,
            captions: None,
            voices,
            many: None,
        };
        let mut tasks = self.transcribe(&[media], &options, 0)?;
        if let (Some(first), false) = (tasks.first().copied(), how.translate.is_empty()) {
            let ask: TranslateAsk = serde_json::from_value(
                json!({ "languages": how.translate, "model": usual.translator, "service": null }),
            )
            .map_err(|_| Problem::Unexpected("api: translation".into()))?;
            tasks.extend(self.translate_after(first, &ask)?);
        }
        Ok(tasks)
    }

    /// Looks at the watched folder once. What was already there when it began to be watched is left alone, and a file is only taken when it stopped
    /// growing. Says how many were taken.
    pub fn watch_once(&self, plan: &WatchPlan, seen: &mut Watched, usual: &Usual) -> Result<usize> {
        let Some(folder) = plan.folder.as_ref().filter(|_| plan.on) else {
            *seen = Watched::default();
            return Ok(0);
        };
        let now = files_of(folder)?;
        if seen.folder.as_ref() != Some(folder) {
            *seen = Watched { known: now.into_iter().collect(), growing: HashMap::new(), folder: Some(folder.clone()) };
            return Ok(0);
        }
        let mut taken = 0;
        let mut growing = HashMap::new();
        for file in now {
            if seen.known.contains(&file) {
                continue;
            }
            let (path, size, date) = &file;
            if *size == 0 || seen.growing.get(path) != Some(&(*size, *date)) {
                growing.insert(path.clone(), (*size, *date));
                continue;
            }
            // Good or bad, it is only tried once.
            seen.known.insert(file.clone());
            let project = match plan.project.filter(|id| self.store().project(*id).is_ok()) {
                Some(id) => id,
                None => self.usual_project(&usual.project)?,
            };
            let how = How {
                model: usual.model.clone(),
                language: plan.language.clone(),
                translate: plan.translate.clone(),
                speakers: plan.speakers,
                names: String::new(),
                treatment: plan.treatment.clone(),
            };
            if self.bring_file(project, path).and_then(|media| self.start(media, &how, usual)).is_ok() {
                taken += 1;
            }
        }
        seen.growing = growing;
        Ok(taken)
    }
}

struct How {
    model: String,
    language: Option<String>,
    translate: Vec<String>,
    speakers: bool,
    names: String,
    treatment: Option<Treatment>,
}

/// The files with sound or picture of a folder, and not of the ones inside it.
fn files_of(folder: &Path) -> Result<Vec<(PathBuf, u64, i64)>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(folder)?.flatten() {
        let Ok(details) = entry.metadata() else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        // A name that begins with a point is of the system, or of a copy that did not end.
        if !details.is_file() || name.starts_with('.') || Format::from_file_name(&name).is_none() {
            continue;
        }
        let date = details.modified().ok().and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok());
        out.push((entry.path(), details.len(), date.map_or(0, |date| i64::try_from(date.as_millis()).unwrap_or(0))));
    }
    out.sort();
    Ok(out)
}

fn task(one: &crate::TaskView) -> Value {
    json!({
        "id": one.task.id, "kind": one.task.kind, "state": one.task.state, "project": one.project, "file": one.task.media, "name": one.name,
        "language": one.language, "problem": one.task.problem,
    })
}
