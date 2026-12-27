//! The kit of who makes plugins: a template, a key, a package, and a check that runs it as the app does.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use cuebrook_plugins::{Allowed, Kind, Manifest, Need, PROTOCOL, Package, Plugins, Version, new_key, pack};
use serde_json::{Value, json};

use crate::Plugin;
use crate::say::words;

type Done<T> = Result<T, String>;

const KIT: &str = include_str!("../templates/kit.rs");

fn said(error: impl std::fmt::Display) -> String {
    error.to_string()
}

pub fn run(order: &Plugin) -> Done<()> {
    match order {
        Plugin::New { folder, kind } => new(folder, kind),
        Plugin::Key { file } => {
            // A key that is lost cannot be made again, so one that is there is never replaced.
            if file.exists() {
                return Err(format!("{} is already there.", file.display()));
            }
            write_secret(file, &new_key().map_err(said)?)?;
            println!("{}", file.display());
            Ok(())
        }
        Plugin::Pack { folder, out, key } => {
            let key = key.as_ref().map(fs::read_to_string).transpose().map_err(said)?;
            let manifest = Manifest::read(&fs::read(folder.join("plugin.json")).map_err(said)?).map_err(said)?;
            let name = format!("{}-{}.cueplugin", manifest.id, manifest.version);
            let out = out.clone().unwrap_or_else(|| folder.join(name));
            let package = pack(folder, &out, key.as_deref()).map_err(said)?;
            println!("{}{}", out.display(), if package.author.is_some() { ", signed" } else { ", not signed" });
            Ok(())
        }
        Plugin::Check { path } => check(path),
    }
}

/// Only the person who made it can read it, where the system knows how.
fn write_secret(file: &Path, text: &str) -> Done<()> {
    let mut options = fs::File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut out = options.open(file).map_err(said)?;
    std::io::Write::write_all(&mut out, text.as_bytes()).map_err(said)
}

fn template(kind: &str) -> Option<(Kind, &'static str, Vec<Need>)> {
    Some(match kind {
        "transcription" => (Kind::Transcription, include_str!("../templates/transcription.rs"), vec![Need::Sound]),
        "translation" => (Kind::Translation, include_str!("../templates/translation.rs"), vec![Need::Texts]),
        "speakers" => (Kind::Speakers, include_str!("../templates/speakers.rs"), vec![Need::Sound]),
        "audio" => (Kind::Audio, include_str!("../templates/audio.rs"), vec![Need::Sound]),
        "export" => (Kind::Export, include_str!("../templates/export.rs"), vec![Need::Texts, Need::Output]),
        "ai" => (Kind::Ai, include_str!("../templates/ai.rs"), vec![Need::Texts]),
        _ => return None,
    })
}

fn new(folder: &Path, kind: &str) -> Done<()> {
    let (kind, code, needs) =
        template(kind).ok_or("the type is transcription, translation, speakers, audio, export or ai")?;
    if folder.exists() {
        return Err(format!("{} is already there.", folder.display()));
    }
    let name: String = folder
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let name = name.trim_matches('-').to_owned();
    let mut manifest = json!({
        "id": format!("com.example.{name}"), "name": name, "description": "", "version": "0.1.0", "cuebrook": env!("CARGO_PKG_VERSION"),
        "protocol": PROTOCOL, "author": "", "kinds": [kind], "needs": needs,
    });
    if kind == Kind::Export {
        manifest["formats"] = json!([{ "id": "tsv", "name": "Table with tabs", "extension": "tsv" }]);
    }
    let text = serde_json::to_string_pretty(&manifest).map_err(said)? + "\n";
    // What cannot be the id of a plugin is said now, and not after an hour of work.
    Manifest::read(text.as_bytes()).map_err(said)?;
    let sound = if kind == Kind::Audio { "base64 = \"0.22\"\n" } else { "" };
    let cargo = format!(
        "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n{sound}serde_json = \"1\"\n\n[profile.release]\nopt-level = \"s\"\nlto = true\nstrip = true\n\n[workspace]\n"
    );
    let build = format!(
        "# {name}\n\n```bash\nrustup target add wasm32-wasip1\ncargo build --release --target wasm32-wasip1\ncp target/wasm32-wasip1/release/{name}.wasm plugin.wasm\ncuebrook plugin check .\ncuebrook plugin pack .\n```\n"
    );
    fs::create_dir_all(folder.join("src")).map_err(said)?;
    for (file, text) in [
        ("plugin.json", text.as_str()),
        ("Cargo.toml", &cargo),
        ("README.md", &build),
        (".gitignore", "target\nplugin.wasm\n*.cueplugin\n*.key\n"),
        ("src/main.rs", code),
        ("src/kit.rs", KIT),
    ] {
        fs::write(folder.join(file), text).map_err(said)?;
    }
    println!("{}", folder.display());
    Ok(())
}

/// Nobody is asked anything while a plugin is checked.
struct Nobody;

impl cuebrook_plugins::Fetch for Nobody {
    fn fetch(&self, _: &Manifest, call: &cuebrook_plugins::Call) -> Result<cuebrook_plugins::Reply, String> {
        println!("  it asks for {} {}", call.method, call.url);
        Err("there is no internet in a check".into())
    }
}

/// Installs it in a place that goes away, with everything allowed, and gives it an example of its kind.
fn check(path: &Path) -> Done<()> {
    let place = tempdir()?;
    let file = if path.is_dir() {
        let out = place.0.join("check.cueplugin");
        pack(path, &out, None).map_err(said)?;
        out
    } else {
        path.to_owned()
    };
    let package = Package::open(&file).map_err(said)?;
    let app: Version = env!("CARGO_PKG_VERSION").parse().map_err(said)?;
    let manifest = &package.manifest;
    println!("{} {} ({})", manifest.name, manifest.version, manifest.id);
    if !manifest.fits(app) {
        return Err(format!(
            "it asks for Cuebrook {} and protocol {}: this is {app} and {PROTOCOL}",
            manifest.cuebrook, manifest.protocol
        ));
    }
    let plugins = Plugins::open(&place.0.join("plugins"), app);
    plugins.install(&file).map_err(said)?;
    plugins.allow(&manifest.id, Allowed { texts: true, sound: true, output: true, internet: true }).map_err(said)?;
    plugins.turn(&manifest.id, true).map_err(said)?;
    let program = std::env::current_exe().map_err(said)?;
    let runner = cuebrook_plugins::Runner::new(program, Arc::new(Nobody));
    for kind in manifest.kinds.iter().filter(|kind| !matches!(kind, Kind::Model | Kind::Provider)) {
        for ask in examples(*kind, manifest) {
            // Three pieces of silence, for the kinds that ask for sound.
            let mut left = 3;
            let mut parts = 0;
            let mut give = || {
                left -= 1;
                Ok((left >= 0).then(|| json!({ "from": (2 - left) * 1_000, "audio": SILENCE.repeat(2_000) })))
            };
            let answer = runner
                .ask(&plugins, &manifest.id, &ask, &AtomicBool::new(false), &mut give, &mut |_| {
                    parts += 1;
                    Ok(())
                })
                .map_err(|error| format!("{kind:?}: {error}"))?;
            println!(
                "  {kind:?}: {}{}",
                short(&answer),
                if parts > 0 { format!(", in {parts} parts") } else { String::new() }
            );
        }
    }
    println!("{}", words().good);
    Ok(())
}

/// Twelve bytes of nothing, in base64.
const SILENCE: &str = "AAAAAAAAAAAAAAAA";

fn short(value: &Value) -> String {
    let text = value.to_string();
    if text.chars().count() > 160 { text.chars().take(160).collect::<String>() + "…" } else { text }
}

fn examples(kind: Kind, manifest: &Manifest) -> Vec<Value> {
    let line = |from: u64, speaker: &str, text: &str| json!({ "from": from, "to": from + 1_500, "speaker": speaker, "text": text, "beside": null });
    match kind {
        Kind::Export => manifest
            .formats
            .iter()
            .map(|format| {
                json!({
                    "do": "export", "format": format.id, "project": "Example", "name": "Interview & <notes>", "language": "en", "length": 4_000,
                    "rate": [30_000, 1_001], "lines": [line(0, "Ana", "Good morning."), line(2_000, "Tom", "“Água” & <b>pão</b>.")],
                })
            })
            .collect(),
        Kind::Translation => vec![json!({
            "do": "translate", "from": "en", "to": "pt-BR", "lines": ["Good morning.", "The river rose."], "terms": [{ "from": "river", "to": "rio" }],
        })],
        Kind::Ai => vec![json!({ "do": "answer", "text": "Answer only with the word yes.", "most": 10 })],
        Kind::Transcription => vec![json!({
            "do": "transcribe", "rate": 16_000, "from": 0, "length": 3_000, "language": null, "expect": "",
        })],
        Kind::Speakers => vec![json!({ "do": "speakers", "rate": 16_000, "length": 3_000, "people": 2 })],
        Kind::Audio => vec![json!({ "do": "audio", "rate": 48_000, "channels": 1, "length": 3_000 })],
        Kind::Provider | Kind::Model => Vec::new(),
    }
}

struct Place(PathBuf);

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn tempdir() -> Done<Place> {
    let dir = std::env::temp_dir().join(format!("cuebrook-check-{}", std::process::id()));
    fs::create_dir_all(&dir).map_err(said)?;
    Ok(Place(dir))
}
