use std::collections::BTreeMap;
use std::fs;
use std::io::{IsTerminal as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use cuebrook_core::{MediaId, Name, Preparation, TaskId, TaskState, language_name};
use cuebrook_library::{
    Acceleration, Batch, Engines, Event, Export, Extensions, FileFormat, Journal, Library, Local, Models as Rack,
    Motors, Options, Pick, Problem, Providers, SubtitleFormat, TranslateAsk, Vault, VoicesAsk, data_dir,
};
use cuebrook_media::Tools;
use cuebrook_models::{ModelKind, State};
use cuebrook_plugins::{Plugins, Version};
use cuebrook_storage::{NewProject, TaskKind};
use serde_json::json;

use crate::say::{problem, words};
use crate::{Convert, Models, People, Transcribe};

type Done<T> = Result<T, String>;

fn said(error: &Problem) -> String {
    problem(error)
}

/// The folder of this program, also when it was called by a link.
fn beside() -> Done<PathBuf> {
    let program = std::env::current_exe().and_then(fs::canonicalize).map_err(|error| error.to_string())?;
    Ok(program.parent().map(Path::to_owned).unwrap_or_default())
}

/// A file that ships with the app: beside the programs, or where each system puts what is not a program.
fn shipped(name: &str) -> PathBuf {
    let beside = beside().unwrap_or_default();
    let places = ["", "../Resources", "../lib/Cuebrook", "../lib/cuebrook"].map(|place| beside.join(place).join(name));
    places.into_iter().find(|path| path.is_file()).unwrap_or_default()
}

pub fn home() -> Done<PathBuf> {
    data_dir().ok_or_else(|| "The system did not say where the data is.".into())
}

fn rack(journal: &Arc<Journal>, tell: impl Fn(Event) + Send + Sync + 'static) -> Done<Arc<Rack>> {
    Ok(Arc::new(Rack::new(&home()?.join("models"), Arc::clone(journal), tell)))
}

/// A library that goes away with the command, whatever happens to it.
struct Bench {
    dir: PathBuf,
    library: Option<Library>,
}

impl Drop for Bench {
    fn drop(&mut self) {
        // The library first: its files are open.
        self.library = None;
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Bench {
    fn library(&self) -> &Library {
        self.library.as_ref().expect("it is only taken when it ends")
    }

    fn open(progress: Arc<Progress>) -> Done<(Self, Arc<Rack>)> {
        let dir = home()?.join("temporary-cli").join(std::process::id().to_string());
        fs::create_dir_all(&dir).map_err(|error| said(&error.into()))?;
        let mut bench = Self { dir: dir.clone(), library: None };
        let journal = Arc::new(Journal::open(&dir, env!("CARGO_PKG_VERSION")));
        let models = rack(&journal, |_| {})?;
        let beside = beside()?;
        let tools = Tools::inside(&beside, "").map_err(|_| said(&Problem::ToolsMissing))?;
        let heard = Arc::clone(&progress);
        let mut library = Library::open(&dir, Some(tools), Arc::clone(&journal), move |event| heard.hear(&event))
            .map_err(|error| said(&error))?;
        let program = beside.join(format!("cuebrook-worker{}", std::env::consts::EXE_SUFFIX));
        let voice = shipped("voice.bin");
        // The card was tried by the app, and what it found is used here too.
        let acceleration = Arc::new(Acceleration::new(
            &home()?,
            card(&program),
            shipped("address.wav"),
            voice.clone(),
            Arc::clone(&journal),
        ));
        let providers = Arc::new(Providers::new(&home()?, models.network(), Vault::default()));
        let app: Version = env!("CARGO_PKG_VERSION").parse().map_err(|_| "a version".to_owned())?;
        let plugins = Arc::new(Plugins::open(&home()?.join("plugins"), app));
        let host = beside.join(format!("cuebrook-cli{}", std::env::consts::EXE_SUFFIX));
        let extensions = Arc::new(Extensions::new(plugins, host, models.network(), Vault::default()));
        let local = Arc::new(Local { models: Arc::clone(&models), program, voice, acceleration });
        let motors: Arc<dyn Engines> = Arc::new(Motors { local, providers, extensions });
        library.start_queue(motors, 1).map_err(|error| said(&error))?;
        bench.library = Some(library);
        Ok((bench, models))
    }
}

/// On a Mac with Intel no card gave the right text, and on Windows and Linux another program uses it.
fn card(program: &Path) -> Option<PathBuf> {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return Some(program.to_owned());
    }
    let other = program.with_file_name(format!("cuebrook-worker-vulkan{}", std::env::consts::EXE_SUFFIX));
    Some(other).filter(|other| other.is_file())
}

/// Shows how far each step is.
struct Progress {
    json: bool,
    /// Name and step of each task, and the last percentage that was said.
    tasks: Mutex<BTreeMap<TaskId, (String, &'static str, u64)>>,
}

impl Progress {
    fn hear(&self, event: &Event) {
        let Event::Transcribing { task, done, total } = event else { return };
        let mut tasks = self.tasks.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((name, step, last)) = tasks.get_mut(task) else { return };
        let percent = (done * 100 / total.max(&1)).min(99);
        if percent > *last {
            *last = percent;
            self.say(name, step, percent);
        }
    }

    fn say(&self, name: &str, step: &str, percent: u64) {
        if self.json {
            println!("{}", json!({ "file": name, "step": step, "percent": percent }));
        } else if std::io::stdout().is_terminal() {
            // One line that changes, and stays when it ends.
            print!("\r\x1b[2K{name}   {step}   {percent}%");
            if percent == 100 {
                println!();
            }
            let _ = std::io::stdout().flush();
        } else if percent == 100 {
            println!("{name}   {step}   100%");
        }
    }
}

fn wait<T>(mut ready: impl FnMut() -> Done<Option<T>>) -> Done<T> {
    loop {
        if let Some(value) = ready()? {
            return Ok(value);
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn format_of(text: &str) -> Done<FileFormat> {
    serde_json::from_value(json!(text.to_lowercase()))
        .map_err(|_| format!("\"{text}\" is not a format. See: cuebrook transcribe --help"))
}

/// The model that was asked for, or the best one that is here.
fn model(models: &Rack, asked: Option<&str>) -> Done<String> {
    let view = models.view().map_err(|error| said(&error))?;
    let here: Vec<_> =
        view.models.iter().filter(|one| one.model.kind == ModelKind::Speech && one.state == State::Installed).collect();
    let own = view.own.iter().map(|one| one.file.clone());
    match asked {
        // "large-v3" is how most people know them.
        Some(asked) => here
            .iter()
            .map(|one| one.model.id.clone())
            .chain(own)
            .find(|id| id == asked || id.strip_prefix("whisper-") == Some(asked))
            .or_else(|| asked.starts_with("plugin:").then(|| asked.to_owned()))
            .ok_or_else(|| said(&Problem::ModelMissing)),
        None => here
            .iter()
            .find(|one| one.model.id == view.suggested)
            .or_else(|| here.iter().max_by_key(|one| one.model.accuracy))
            .map(|one| one.model.id.clone())
            .ok_or_else(|| words().no_model.into()),
    }
}

pub fn transcribe(ask: &Transcribe) -> Done<()> {
    // Everything that can be wrong is said before the first minute of work.
    let formats = ask.export.iter().map(|text| format_of(text)).collect::<Done<Vec<_>>>()?;
    for code in ask.translate.iter().chain(&ask.language) {
        language_name(code).ok_or_else(|| format!("\"{code}\" is not a language, such as pt-BR"))?;
    }
    let mut files = Vec::new();
    for file in &ask.files {
        // The prefix that Windows puts on a whole path is not understood by every program.
        files.push(
            std::path::absolute(file)
                .ok()
                .filter(|path| path.is_file())
                .ok_or_else(|| format!("{}: {}", file.display(), said(&Problem::FileMissing)))?,
        );
    }
    if let Some(out) = &ask.out {
        fs::create_dir_all(out).map_err(|error| format!("{}: {}", out.display(), said(&error.into())))?;
    }
    let progress = Arc::new(Progress { json: ask.json, tasks: Mutex::default() });
    let (bench, models) = Bench::open(Arc::clone(&progress))?;
    let model = model(&models, ask.model.as_deref())?;
    let translator = if ask.translate.is_empty() { None } else { Some(translator(&models)?) };
    let library = bench.library();
    let project = NewProject { name: Name::new("CLI").map_err(|error| format!("{error:?}"))?, folder: None };
    let project = library.change(|store, now| store.create_project(&project, now)).map_err(|error| said(&error))?;
    let (mut made, mut failed) = (Vec::new(), 0);
    for file in &files {
        let name = file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let one = One { library, progress: &progress, name: &name, file, project };
        match one.run(ask, &model, translator.as_deref(), &formats) {
            Ok(files) => made.extend(files),
            Err(why) => {
                // One that fails does not stop the others.
                failed += 1;
                eprintln!("{name}: {why}");
            }
        }
    }
    if ask.json {
        println!("{}", json!({ "made": made }));
    } else if !made.is_empty() {
        println!("{}:", words().made);
        made.iter().for_each(|path| println!("  {}", path.display()));
    }
    if failed == 0 { Ok(()) } else { Err(format!("{failed} / {}", files.len())) }
}

fn translator(models: &Rack) -> Done<String> {
    let view = models.view().map_err(|error| said(&error))?;
    let here =
        |one: &&cuebrook_library::ModelView| one.model.kind == ModelKind::Translation && one.state == State::Installed;
    let mut all = view.models.iter().filter(here);
    all.clone()
        .find(|one| one.model.id == view.suggested_translator)
        .or_else(|| all.next())
        .map(|one| one.model.id.clone())
        .ok_or_else(|| said(&Problem::ModelMissing))
}

struct One<'a> {
    library: &'a Library,
    progress: &'a Progress,
    name: &'a str,
    file: &'a Path,
    project: cuebrook_core::ProjectId,
}

impl One<'_> {
    fn run(
        &self,
        ask: &Transcribe,
        model: &str,
        translator: Option<&str>,
        formats: &[FileFormat],
    ) -> Done<Vec<PathBuf>> {
        let media = self.bring()?;
        let voices = ask.speakers.map(|people| VoicesAsk {
            people: if let People::Some(count) = people { Some(count) } else { None },
            name: "Speaker".into(),
            roles: false,
            remember: false,
            plugin: None,
        });
        let options = Options {
            model: model.to_owned(),
            service: None,
            language: ask.language.clone(),
            prompt: ask.names.clone(),
            beam: 5,
            captions: Some(cuebrook_subtitles::Style::default()),
            voices,
            many: None,
        };
        let fail = |error: Problem| said(&error);
        let task = self.library.transcribe(&[media], &options, 0).map_err(fail)?[0];
        self.watch(task, words().transcription)?;
        let main = self.library.main_layer(media).map_err(fail)?.ok_or(words().no_text)?;
        let mut layers = vec![main];
        if let Some(translator) = translator {
            for language in &ask.translate {
                let ask: TranslateAsk =
                    serde_json::from_value(json!({ "languages": [language], "model": translator, "service": null }))
                        .map_err(|error| error.to_string())?;
                let task = self.library.translate(&[media], &ask).map_err(fail)?[0];
                self.watch(task, words().translation)?;
                layers.extend(self.library.store().task(task).map_err(|error| fail(error.into()))?.layer);
            }
        }
        let folder = ask.out.clone().unwrap_or_else(|| self.file.parent().map(Path::to_owned).unwrap_or_default());
        let how = json!({
            "layers": layers, "formats": [], "name": "{media}_{language}", "folders": false, "speakers": ask.speakers.is_some(), "times": false,
        });
        let mut batch: Batch = serde_json::from_value(how).map_err(|error| error.to_string())?;
        batch.formats = formats.to_vec();
        let mut made = Vec::new();
        for (path, export) in self.library.plan(&batch).map_err(fail)? {
            made.push(self.write(&folder.join(path), &export)?);
        }
        // The next file starts with an empty desk.
        self.library.remove_media(media).map_err(fail)?;
        Ok(made)
    }

    /// Never over a file that is there.
    fn write(&self, path: &Path, export: &Export) -> Done<PathBuf> {
        let free = cuebrook_library::free_name(path);
        self.library.export(export, &free).map_err(|error| said(&error))?;
        Ok(free)
    }

    fn bring(&self) -> Done<MediaId> {
        let fail = |error: Problem| said(&error);
        self.library.start_import(vec![self.file.to_owned()], false).map_err(fail)?;
        wait(|| Ok((!self.library.import_view().busy).then_some(())))?;
        let media = *self
            .library
            .accept_import(self.project, &[Pick { file: 0, stream: None }])
            .map_err(fail)?
            .first()
            .ok_or_else(|| said(&Problem::NoSound))?;
        let start = Instant::now();
        wait(|| {
            let state = self.library.store().one_media(media).map_err(|error| fail(error.into()))?.media.preparation;
            match state {
                Preparation::Done => Ok(Some(())),
                Preparation::Failed => Err(said(&Problem::NoSound)),
                _ => Ok(None),
            }
        })?;
        if start.elapsed() > Duration::from_secs(2) {
            self.progress.say(self.name, words().preparing, 100);
        }
        Ok(media)
    }

    fn watch(&self, task: TaskId, step: &'static str) -> Done<()> {
        let place = (self.name.to_owned(), step, 0);
        self.progress.tasks.lock().unwrap_or_else(PoisonError::into_inner).insert(task, place);
        wait(|| {
            let one = self.library.store().task(task).map_err(|error| said(&error.into()))?;
            debug_assert!(matches!(one.kind, TaskKind::Transcribe | TaskKind::Translate));
            match one.state {
                TaskState::Done => Ok(Some(())),
                TaskState::Failed => Err(one.problem.unwrap_or_default()),
                _ => Ok(None),
            }
        })?;
        self.progress.say(self.name, step, 100);
        Ok(())
    }
}

pub fn convert(ask: &Convert) -> Done<()> {
    let end = ask.out.extension().map(|end| end.to_string_lossy().into_owned()).unwrap_or_default();
    let format: SubtitleFormat = serde_json::from_value(json!(end.to_lowercase()))
        .map_err(|_| format!("\"{end}\" is not a format of subtitles"))?;
    let bytes = fs::read(&ask.file).map_err(|error| format!("{}: {}", ask.file.display(), said(&error.into())))?;
    let opened = cuebrook_subtitles::read(&bytes).map_err(|_| said(&Problem::NotSubtitles))?;
    if ask.out.exists() {
        return Err(format!("{} is already there.", ask.out.display()));
    }
    fs::write(&ask.out, cuebrook_subtitles::write(&opened.cues, format)).map_err(|error| said(&error.into()))
}

pub fn models(order: &Models) -> Done<()> {
    let dir = home()?;
    let journal = Arc::new(Journal::open(&dir.join("temporary-cli"), env!("CARGO_PKG_VERSION")));
    let rack = rack(&journal, |_| {})?;
    let fail = |error: Problem| said(&error);
    match order {
        Models::List => {
            for one in rack.view().map_err(fail)?.models {
                let here = if one.state == State::Installed { words().here } else { "" };
                #[allow(clippy::cast_precision_loss, reason = "a size to be read")]
                let size = one.model.size as f64 / 1e6;
                println!("{:<32} {size:>7.0} MB  {here}", one.model.id);
            }
            Ok(())
        }
        Models::Get { id } => {
            rack.download(id).map_err(fail)?;
            let mut last = 0;
            wait(|| {
                let view = rack.view().map_err(fail)?;
                let one =
                    view.models.iter().find(|one| one.model.id == *id).ok_or_else(|| said(&Problem::ModelMissing))?;
                if let Some(problem) = &one.problem {
                    return Err(said(problem));
                }
                let percent = one.arriving.map_or(100, |bytes| (bytes * 100 / one.model.size.max(1)).min(99));
                if percent != last {
                    last = percent;
                    print!("\r{id}   {}   {percent}%", words().bringing);
                    let _ = std::io::stdout().flush();
                }
                Ok((one.state == State::Installed && one.arriving.is_none()).then(|| println!()))
            })
        }
        Models::Remove { id } => rack.remove(id).map_err(fail),
    }
}
