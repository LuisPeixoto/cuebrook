//! The example plugins in the places of the app: a sound that goes through one, and a text that another one exports.
//! `tools/build-plugins.sh && cargo test -p cuebrook-cli --test library -- --ignored`

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cuebrook_core::treat::Treatment;
use cuebrook_core::{Name, Origin, Preparation, Segment, TaskState};
use cuebrook_library::{
    Acceleration, Export, Extensions, Journal, Library, Local, Models, Motors, Pick, Problem, Providers, SoundChoice,
    Vault,
};
use cuebrook_media::Tools;
use cuebrook_plugins::{Allowed, Plugins, Version};
use cuebrook_storage::{NewLayer, NewProject};

fn here(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)
}

fn wait<T>(mut ready: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(value) = ready() {
            return value;
        }
        assert!(start.elapsed() < Duration::from_secs(60), "it took too long");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn plugin(name: &str) -> PathBuf {
    let start = format!("{name}-");
    let mut all = fs::read_dir(here("plugins/dist")).expect("run tools/build-plugins.sh").flatten();
    all.find(|one| one.file_name().to_string_lossy().starts_with(&start)).expect("a plugin was not built").path()
}

/// A second of a low hum, that is wind, with a tone above it, that is not.
fn sound(path: &Path) {
    let samples: Vec<u8> = (0..48_000 * 4)
        .flat_map(|at| {
            let turn = f64::from(at) / 48_000.0 * std::f64::consts::TAU;
            #[allow(clippy::cast_possible_truncation, reason = "it is inside 16 bits")]
            let value = ((turn * 25.0).sin() * 16_000.0 + (turn * 1_000.0).sin() * 1_600.0) as i16;
            value.to_le_bytes()
        })
        .collect();
    let size = u32::try_from(samples.len()).unwrap();
    let mut bytes = [&b"RIFF"[..], &(size + 36).to_le_bytes(), b"WAVEfmt ", &16_u32.to_le_bytes()].concat();
    bytes.extend([1_u16, 1].iter().flat_map(|value| value.to_le_bytes()));
    bytes.extend([48_000_u32, 96_000].iter().flat_map(|value| value.to_le_bytes()));
    bytes.extend([2_u16, 16].iter().flat_map(|value| value.to_le_bytes()));
    bytes.extend([&b"data"[..], &size.to_le_bytes(), &samples].concat());
    fs::write(path, bytes).unwrap();
}

#[test]
#[ignore = "it needs tools/build-plugins.sh"]
fn a_sound_goes_through_one_and_a_text_goes_out_by_another() {
    let (home, files) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let binaries = here("apps/desktop/src-tauri/binaries");
    let name = fs::read_dir(&binaries)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .find(|name| name.starts_with(&format!("cuebrook-ffprobe-{}-", std::env::consts::ARCH)))
        .expect("run tools/build-ffmpeg.sh");
    let after = name.trim_end_matches(std::env::consts::EXE_SUFFIX).trim_start_matches("cuebrook-ffprobe").to_owned();
    let tools = Tools::inside(&binaries, &after).unwrap();
    let journal = Arc::new(Journal::open(home.path(), "test"));
    let models = Arc::new(Models::new(&home.path().join("models"), Arc::clone(&journal), |_| {}));
    let vault = Vault::named("Cuebrook test");
    let plugins = Arc::new(Plugins::open(&home.path().join("plugins"), Version(1, 0, 0)));
    let program = PathBuf::from(env!("CARGO_BIN_EXE_cuebrook-cli"));
    let extensions = Arc::new(Extensions::new(Arc::clone(&plugins), program, models.network(), vault.clone()));
    let none = PathBuf::new;
    let acceleration = Arc::new(Acceleration::new(home.path(), None, none(), none(), Arc::clone(&journal)));
    let motors = Motors {
        local: Arc::new(Local { models: Arc::clone(&models), program: none(), voice: none(), acceleration }),
        providers: Arc::new(Providers::new(home.path(), models.network(), vault)),
        extensions: Arc::clone(&extensions),
    };
    let mut library = Library::open(home.path(), Some(tools), journal, |_| {}).unwrap();
    library.start_queue(Arc::new(motors), 1).unwrap();
    let new = NewProject { name: Name::new("Rio & mar").unwrap(), folder: None };
    let project = library.change(|store, now| store.create_project(&new, now)).unwrap();
    sound(&files.path().join("wind.wav"));
    library.start_import(vec![files.path().join("wind.wav")], false).unwrap();
    wait(|| (!library.import_view().busy).then_some(()));
    let media = library.accept_import(project, &[Pick { file: 0, stream: None }]).unwrap()[0];
    let ready = || library.store().one_media(media).unwrap().media.preparation == Preparation::Done;
    wait(|| ready().then_some(()));

    // Off, it does nothing, and says why.
    let wind = extensions.install(&plugin("wind")).unwrap().plugin.manifest.id;
    let treatment = Treatment { plugin: Some(wind.clone()), ..Treatment::default() };
    library.choose_sound(media, SoundChoice { treatment, before_text: false }).unwrap();
    let ends = |state| {
        let task = library.treat_sound(media).unwrap();
        wait(|| {
            let one = library.store().task(task).unwrap();
            matches!(one.state, TaskState::Done | TaskState::Failed).then(|| assert_eq!(one.state, state, "{one:?}"));
            (one.state == state).then_some(one)
        })
    };
    assert_eq!(ends(TaskState::Failed).problem.as_deref(), Some("plugin-missing"));
    plugins.turn(&wind, true).unwrap();
    assert_eq!(ends(TaskState::Failed).problem.as_deref(), Some("plugin-not-allowed"));
    plugins.allow(&wind, Allowed { sound: true, ..Allowed::default() }).unwrap();
    ends(TaskState::Done);
    let treated = library.sound_view(media, false).unwrap().treated.unwrap();
    // The hum was at -6 dB and the tone is at -26. A filter takes a moment to begin, so the peak is a little above the tone.
    assert!((-27.0..-20.0).contains(&treated.level.peak), "{:?}", treated.level.peak);
    assert_eq!(treated.map.pieces.len(), 1, "no moment changed its place");

    let layer = {
        let mut store = library.store();
        let (kind, language) = (cuebrook_core::LayerKind::Transcript, "pt-BR".to_owned());
        let new = NewLayer { media, kind, language, source: None, name: String::new(), engine: String::new() };
        let layer = store.add_layer(&new, cuebrook_core::Moment(1)).unwrap();
        let line = Segment::new(500, 2_000, "Pão & água, disse <ele>.", Origin::Machine);
        store.add_segments(layer, &[line]).unwrap();
        layer
    };
    let cut = extensions.install(&plugin("final-cut")).unwrap().plugin.manifest.id;
    plugins.turn(&cut, true).unwrap();
    let ask: Export = serde_json::from_value(serde_json::json!({ "layer": layer, "format": "txt" })).unwrap();
    let export = || library.export_with(&extensions, &cut, "fcpxml", &ask, files.path());
    assert!(matches!(export(), Err(Problem::PluginNotAllowed(_))));
    plugins.allow(&cut, Allowed { texts: true, output: true, ..Allowed::default() }).unwrap();
    assert_eq!(export().unwrap(), ["wind.fcpxml"]);
    assert_eq!(export().unwrap(), ["wind (2).fcpxml"], "what is there is not replaced");
    let text = fs::read_to_string(files.path().join("wind.fcpxml")).unwrap();
    assert!(text.contains("Pão &amp; água, disse &lt;ele&gt;.") && text.contains("Rio &amp; mar"), "{text}");
    assert!(matches!(library.export_with(&extensions, &cut, "other", &ask, files.path()), Err(Problem::PluginMissing)));
}
