//! New versions of the app and of the programs that it uses (docs/adr/0017-updates.md). What can be installed is said by a list that is signed, and
//! nothing that is not in it is ever opened.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock};

use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use cuebrook_core::Moment;
use cuebrook_network::{Network, Purpose};
use cuebrook_plugins::Version;
use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use crate::fetch::{self, Promise};
use crate::share::broken;
use crate::{Problem, Result, lock, now};

/// The key of who publishes. Empty until the first release that is signed, and then nothing can be updated by itself.
const KEY: &str = include_str!("../release.pub");
const PLACE: &str = "https://raw.githubusercontent.com/LuisPeixoto/cuebrook/main/releases/";
const DAY: i64 = 86_400_000;

/// The programs that come with the app, and the versions of `tools/build-*.sh`.
const SHIPPED: [(&str, &str, &str, &[&str]); 4] = [
    ("whisper", "whisper.cpp", "1.9.6", &["cuebrook-worker", "cuebrook-worker-vulkan"]),
    ("llama", "llama.cpp", "1.2.0", &["cuebrook-writer", "cuebrook-writer-vulkan"]),
    ("sherpa", "sherpa-onnx", "2.0.4", &["cuebrook-voice"]),
    ("ffmpeg", "FFmpeg", "9.0.3", &["cuebrook-ffmpeg", "cuebrook-ffprobe", "cuebrook-ffmpeg-vaapi"]),
];
const GLOSSARY: &str = "geopolitics";
/// The largest program that a component can bring.
const LARGEST: u64 = 1 << 30;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    #[default]
    Stable,
    Preview,
}

/// What the person chose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdatePlan {
    /// Asks for the list once a day.
    pub look: bool,
    /// Brings the programs without asking.
    pub components: bool,
    pub channel: Channel,
}

impl Default for UpdatePlan {
    fn default() -> Self {
        Self { look: true, components: false, channel: Channel::Stable }
    }
}

/// The list, as it is published: a text, and the signature of that same text.
#[derive(Serialize, Deserialize)]
struct Envelope {
    release: String,
    signature: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Release {
    version: String,
    #[serde(default)]
    notes: BTreeMap<String, String>,
    /// By the system, the processor and the kind of installer: `macos-x86_64-app`.
    files: BTreeMap<String, Promise>,
    #[serde(default)]
    components: Vec<Component>,
}

#[derive(Debug, Clone, Deserialize)]
struct Component {
    id: String,
    version: String,
    /// The versions of the app that it was tried with.
    apps: BTreeSet<String>,
    /// By the system and the processor, or `any`.
    files: BTreeMap<String, Promise>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct State {
    plan: UpdatePlan,
    looked: Option<Moment>,
    list: Option<Envelope>,
    /// The version that goes in when the app closes.
    waiting: Option<String>,
}

/// What is in the folder of the programs that were updated.
#[derive(Default, Serialize, Deserialize)]
struct Active {
    /// Another version of the app brings its own programs, and these ones stop being used.
    app: String,
    versions: BTreeMap<String, String>,
    sums: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NewApp {
    pub version: String,
    pub notes: BTreeMap<String, String>,
    /// None when this copy of the app cannot install it by itself.
    pub size: Option<u64>,
    /// It is here, whole.
    pub ready: bool,
    /// It goes in when the app closes.
    pub waiting: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ComponentView {
    pub id: String,
    pub name: String,
    pub installed: String,
    /// Only when it is newer.
    pub available: Option<String>,
    pub size: u64,
    /// It is here, and is used the next time that the app opens.
    pub ready: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdatesView {
    /// This copy knows who publishes, so it can check what arrives.
    pub signed: bool,
    pub plan: UpdatePlan,
    pub looked: Option<Moment>,
    pub app: Option<NewApp>,
    pub components: Vec<ComponentView>,
}

pub struct Updates {
    /// The folder of the data.
    dir: PathBuf,
    network: Arc<Network>,
    app: Version,
    /// `macos-x86_64`, and the kind of installer when this copy can replace itself.
    system: String,
    kind: Option<String>,
    key: Option<Vec<u8>>,
    place: String,
    shipped: PathBuf,
    programs: OnceLock<PathBuf>,
    state: Mutex<State>,
    /// One at a time.
    turn: Mutex<()>,
}

fn version(text: &str) -> Option<Version> {
    text.parse().ok()
}

fn unexpected() -> Problem {
    Problem::Unexpected("updates: the list".into())
}

fn write<T: Serialize>(path: &Path, what: &T) -> Result<()> {
    let fresh = path.with_extension("new");
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(&fresh, serde_json::to_vec_pretty(what).map_err(|_| unexpected())?)?;
    Ok(fs::rename(fresh, path)?)
}

fn read<T: for<'a> Deserialize<'a> + Default>(path: &Path) -> T {
    fs::read(path).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
}

impl Updates {
    /// `kind` is how this copy was installed: `app`, `appimage`, `exe` or `msi`. A package of Linux is updated by its own system.
    pub fn new(dir: &Path, network: Arc<Network>, app: Version, kind: Option<&str>, shipped: &Path) -> Self {
        let key = STANDARD.decode(KEY.trim()).ok().filter(|key| key.len() == 32);
        Self::with(dir, network, app, kind, shipped, key, PLACE.into())
    }

    /// With another publisher and another place, for the checks.
    pub fn with(
        dir: &Path,
        network: Arc<Network>,
        app: Version,
        kind: Option<&str>,
        shipped: &Path,
        key: Option<Vec<u8>>,
        place: String,
    ) -> Self {
        let system = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
        Self {
            state: Mutex::new(read(&dir.join("updates.json"))),
            dir: dir.to_owned(),
            network,
            app,
            system,
            kind: kind.map(str::to_owned),
            key,
            place,
            shipped: shipped.to_owned(),
            programs: OnceLock::new(),
            turn: Mutex::default(),
        }
    }

    fn save(&self, state: &State) -> Result<()> {
        write(&self.dir.join("updates.json"), state)
    }

    /// What the list says, when its signature is the one of who publishes. It is checked each time that it is read, also when it was already here.
    fn check(&self, list: &Envelope) -> Result<Release> {
        let key = self.key.as_ref().ok_or(Problem::NotSigned)?;
        let signature = STANDARD.decode(&list.signature).map_err(|_| Problem::FileChanged)?;
        UnparsedPublicKey::new(&ED25519, key)
            .verify(list.release.as_bytes(), &signature)
            .map_err(|_| Problem::FileChanged)?;
        serde_json::from_str(&list.release).map_err(|_| unexpected())
    }

    fn release(&self) -> Option<Release> {
        lock(&self.state).list.as_ref().and_then(|list| self.check(list).ok())
    }

    pub fn plan(&self) -> UpdatePlan {
        lock(&self.state).plan.clone()
    }

    pub fn set_plan(&self, plan: UpdatePlan) -> Result<()> {
        let mut state = lock(&self.state);
        if plan.channel != state.plan.channel {
            (state.list, state.looked, state.waiting) = (None, None, None);
        }
        state.plan = plan;
        self.save(&state)
    }

    /// Asks for the list. Only a number of version comes, and nothing goes.
    pub fn look(&self) -> Result<()> {
        if self.key.is_none() {
            return Err(Problem::NotSigned);
        }
        let channel = self.plan().channel;
        let name = if channel == Channel::Stable { "stable" } else { "preview" };
        let list = match fetch::text(&self.network, &format!("{}{name}.json", self.place), Purpose::Update) {
            Ok(text) => {
                let list: Envelope = serde_json::from_str(&text).map_err(|_| unexpected())?;
                let new = self.check(&list)?;
                // An old list, with its good signature, could hide that there is a correction.
                if self.release().and_then(|old| version(&old.version)) > version(&new.version) {
                    return Err(Problem::FileChanged);
                }
                Some(list)
            }
            // Nothing was published in this channel yet.
            Err(Problem::NotFound) => None,
            Err(problem) => return Err(problem),
        };
        let mut state = lock(&self.state);
        (state.list, state.looked) = (list, Some(now()));
        self.save(&state)
    }

    /// It is time to look again, and the person wants it.
    pub fn is_due(&self) -> bool {
        let state = lock(&self.state);
        self.key.is_some()
            && !self.network.is_offline()
            && state.plan.look
            && state.looked.is_none_or(|at| now().0 - at.0 >= DAY)
    }

    /// The file of the new version of the app, for this system.
    fn new_app(&self) -> Option<(Release, Option<Promise>)> {
        let release = self.release().filter(|release| version(&release.version) > Some(self.app))?;
        let file = self.kind.as_ref().and_then(|kind| release.files.get(&format!("{}-{kind}", self.system))).cloned();
        Some((release, file))
    }

    fn file_of(&self, version: &str, promise: &Promise) -> PathBuf {
        let name = promise.url.rsplit('/').next().unwrap_or_default();
        let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || "._-".contains(*c)).collect();
        self.dir.join("updates").join(version).join(name)
    }

    fn component(&self, id: &str) -> Option<(Component, Promise)> {
        let app = self.app.to_string();
        let one = self.release()?.components.into_iter().find(|one| one.id == id && one.apps.contains(&app))?;
        let file = one.files.get(&self.system).or_else(|| one.files.get("any"))?.clone();
        Some((one, file))
    }

    fn folder(&self) -> PathBuf {
        self.dir.join("components")
    }

    fn active(&self) -> Active {
        let active: Active = read(&self.folder().join("active.json"));
        if active.app == self.app.to_string() { active } else { Active::default() }
    }

    /// Where the programs are: the ones of the app, or the folder of the ones that were updated. That one is only used when each of them is what arrived.
    /// It is the same for as long as the app is open: what arrives meanwhile is for the next time.
    pub fn programs(&self) -> PathBuf {
        self.programs.get_or_init(|| self.find_programs()).clone()
    }

    fn find_programs(&self) -> PathBuf {
        let (active, folder) = (self.active(), self.folder().join("programs"));
        let right = |(name, sum): (&String, &String)| fetch::checksum(&folder.join(name)).is_ok_and(|one| one == *sum);
        let any = active.versions.keys().any(|id| id != GLOSSARY);
        if any && !active.sums.is_empty() && active.sums.iter().all(right) { folder } else { self.shipped.clone() }
    }

    pub fn view(&self) -> UpdatesView {
        let (active, new) = (self.active(), self.new_app());
        let mut components: Vec<_> =
            SHIPPED.iter().map(|(id, name, version, _)| (*id, *name, (*version).to_owned())).collect();
        components.push((GLOSSARY, GLOSSARY, crate::ready::made()));
        let state = lock(&self.state);
        let waiting = state.waiting.clone();
        let (plan, looked) = (state.plan.clone(), state.looked);
        drop(state);
        UpdatesView {
            signed: self.key.is_some(),
            plan,
            looked,
            app: new.map(|(release, file)| NewApp {
                ready: file.as_ref().is_some_and(|file| self.file_of(&release.version, file).is_file()),
                size: file.map(|file| file.size),
                waiting: waiting.as_ref() == Some(&release.version),
                version: release.version,
                notes: release.notes,
            }),
            components: components
                .into_iter()
                .map(|(id, name, shipped)| {
                    let arrived = active.versions.get(id).cloned();
                    let installed = arrived.clone().unwrap_or(shipped);
                    let offer = self.component(id).filter(|(one, _)| newer(&one.version, &installed));
                    ComponentView {
                        id: id.to_owned(),
                        name: name.to_owned(),
                        size: offer.as_ref().map_or(0, |(_, file)| file.size),
                        available: offer.map(|(one, _)| one.version),
                        installed,
                        ready: arrived.is_some(),
                    }
                })
                .collect(),
        }
    }

    /// Brings the new version of the app. It is not opened yet.
    pub fn bring_app(&self, cancel: &AtomicBool, told: &mut dyn FnMut(u64)) -> Result<()> {
        let _turn = lock(&self.turn);
        let (release, file) = self.new_app().ok_or(Problem::NotFound)?;
        let file = file.ok_or(Problem::NotFound)?;
        // What came for another version is not used any more.
        let _ = fs::remove_dir_all(self.dir.join("updates"));
        fetch::file(&self.network, &file, Purpose::Update, &self.file_of(&release.version, &file), cancel, told)
    }

    /// The version that is here goes in when the app closes, or does not.
    pub fn wait(&self, on: bool) -> Result<()> {
        let version = self.view().app.filter(|app| app.ready && on).map(|app| app.version);
        if on && version.is_none() {
            return Err(Problem::NotFound);
        }
        let mut state = lock(&self.state);
        state.waiting = version;
        self.save(&state)
    }

    /// The installer that waits, checked again against the signed list just before it is opened. It is only given once.
    pub fn take_waiting(&self) -> Option<PathBuf> {
        let waiting = {
            let mut state = lock(&self.state);
            let waiting = state.waiting.take()?;
            self.save(&state).ok()?;
            waiting
        };
        let (release, file) = self.new_app().filter(|(release, _)| release.version == waiting)?;
        let (promise, path) = (file.as_ref()?, self.file_of(&release.version, file.as_ref()?));
        (fetch::checksum(&path).ok()? == promise.sha256.to_lowercase()).then_some(path)
    }

    /// Brings a program or the glossary. It is used the next time that the app opens, and goes away when the app itself is updated.
    pub fn bring_component(&self, id: &str, cancel: &AtomicBool, told: &mut dyn FnMut(u64)) -> Result<()> {
        let _turn = lock(&self.turn);
        let (one, promise) = self.component(id).ok_or(Problem::NotFound)?;
        let folder = self.folder();
        let arrived = folder.join("arriving");
        fetch::file(&self.network, &promise, Purpose::Update, &arrived, cancel, told)?;
        let answer = self.put(&one, &arrived);
        let _ = fs::remove_file(arrived);
        answer
    }

    fn put(&self, one: &Component, arrived: &Path) -> Result<()> {
        let folder = self.folder();
        let mut active = self.active();
        active.app = self.app.to_string();
        if one.id == GLOSSARY {
            let text = fs::read_to_string(arrived)?;
            crate::ready::check(&text)?;
            fs::rename(arrived, folder.join("geopolitics.json"))?;
        } else {
            let (_, _, _, names) = SHIPPED.iter().find(|(id, ..)| *id == one.id).ok_or(Problem::NotFound)?;
            let (place, fresh) = (folder.join("programs"), folder.join("programs.new"));
            let _ = fs::remove_dir_all(&fresh);
            fs::create_dir_all(&fresh)?;
            // Every program lives in one folder, so all of them go: the ones of the app, or the ones that were already updated.
            let from = self.find_programs();
            let mut zip = ZipArchive::new(BufReader::new(File::open(arrived)?)).map_err(broken)?;
            active.sums.clear();
            for name in SHIPPED.iter().flat_map(|(.., names)| names.iter()).chain(&["cuebrook-cli"]) {
                let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
                let to = fresh.join(&file);
                let mine = names.contains(name);
                match zip.by_name(&file) {
                    Ok(mut inside) if mine && inside.size() <= LARGEST => {
                        io::copy(&mut inside, &mut File::create(&to)?)?;
                        #[cfg(unix)]
                        fs::set_permissions(&to, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
                    }
                    _ if from.join(&file).is_file() => drop(fs::copy(from.join(&file), &to)?),
                    _ => continue,
                }
                active.sums.insert(file, fetch::checksum(&to)?);
            }
            let old = folder.join("programs.old");
            let _ = fs::remove_dir_all(&old);
            if place.exists() {
                fs::rename(&place, &old)?;
            }
            fs::rename(&fresh, &place)?;
            // On Windows a program that is running cannot leave. It goes the next time.
            let _ = fs::remove_dir_all(old);
        }
        active.versions.insert(one.id.clone(), one.version.clone());
        write(&folder.join("active.json"), &active)
    }

    /// Takes away what an update of the app made useless.
    pub fn tidy(&self) {
        if self.active().versions.is_empty() {
            let _ = fs::remove_dir_all(self.folder());
        }
        if self.new_app().is_none() {
            let _ = fs::remove_dir_all(self.dir.join("updates"));
        }
    }
}

/// A date is newer when it comes after, as a text. A version, when its numbers are larger.
fn newer(one: &str, other: &str) -> bool {
    match (version(one), version(other)) {
        (Some(one), Some(other)) => one > other,
        _ => one > other,
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair as _};

    use super::*;
    use crate::fetch::tests::{promise, serve};

    #[test]
    fn the_versions_are_the_ones_that_are_built() {
        for (id, _, version, _) in SHIPPED {
            let script = match id {
                "whisper" => "worker",
                "llama" => "writer",
                "sherpa" => "voice",
                other => other,
            };
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../tools/build-{script}.sh"));
            assert!(fs::read_to_string(path).unwrap().contains(&format!("version={version}")), "{id}");
        }
    }

    struct Publisher(Ed25519KeyPair);

    impl Publisher {
        fn new(seed: u8) -> Self {
            Self(Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap())
        }

        fn sign(&self, release: &serde_json::Value) -> Vec<u8> {
            let release = release.to_string();
            let signature = STANDARD.encode(self.0.sign(release.as_bytes()));
            serde_json::to_vec(&Envelope { release, signature }).unwrap()
        }

        fn key(&self) -> Vec<u8> {
            self.0.public_key().as_ref().to_vec()
        }
    }

    fn zipped(name: &str, bytes: &[u8]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        let how = zip::write::SimpleFileOptions::default();
        zip.start_file(format!("{name}{}", std::env::consts::EXE_SUFFIX), how).unwrap();
        zip.write_all(bytes).unwrap();
        zip.start_file("../../evil", how).unwrap();
        zip.write_all(b"evil").unwrap();
        zip.finish().unwrap().into_inner()
    }

    fn quiet() -> impl FnMut(u64) {
        |_| {}
    }

    #[test]
    fn only_what_the_publisher_signed_goes_in_and_components_go_by_themselves() {
        let (us, them) = (Publisher::new(1), Publisher::new(2));
        let system = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
        let (installer, program) = (b"a new app".to_vec(), zipped("cuebrook-worker", b"a new whisper"));
        let files = serve(
            [("/1.1.0/new.exe".to_owned(), installer.clone()), ("/worker.zip".to_owned(), program.clone())].into(),
        );
        let entry = |promise: Promise| serde_json::to_value(promise).unwrap();
        let release = |version: &str| {
            serde_json::json!({
                "version": version, "notes": { "en": "Faster" },
                "files": { format!("{system}-app"): entry(promise(&files, "/1.1.0/new.exe", &installer)) },
                "components": [
                    { "id": "whisper", "version": "1.10.0", "apps": ["1.0.0"], "files": { &system: entry(promise(&files, "/worker.zip", &program)) } },
                    { "id": "llama", "version": "9.0.0", "apps": ["2.0.0"], "files": { &system: entry(promise(&files, "/worker.zip", &program)) } },
                ],
            })
        };
        let (home, shipped) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        for name in ["cuebrook-worker", "cuebrook-writer", "cuebrook-voice", "cuebrook-ffmpeg", "cuebrook-ffprobe"] {
            fs::write(shipped.path().join(format!("{name}{}", std::env::consts::EXE_SUFFIX)), name).unwrap();
        }
        let network = Arc::new(Network::default());
        let with = |app: Version, kind: Option<&str>, list: Vec<u8>| {
            let place = serve([("/stable.json".to_owned(), list)].into()) + "/";
            Updates::with(home.path(), Arc::clone(&network), app, kind, shipped.path(), Some(us.key()), place)
        };
        let app = Version(1, 0, 0);

        let bad = with(app, Some("app"), them.sign(&release("1.1.0")));
        assert_eq!(bad.look(), Err(Problem::FileChanged), "another publisher");
        assert!(bad.view().app.is_none() && bad.is_due());

        let updates = with(app, Some("app"), us.sign(&release("1.1.0")));
        updates.look().unwrap();
        assert!(!updates.is_due(), "once a day");
        let new = updates.view().app.unwrap();
        assert_eq!((new.version.as_str(), new.size, new.ready), ("1.1.0", Some(9), false));
        assert_eq!(updates.wait(true), Err(Problem::NotFound), "it did not arrive yet");
        updates.bring_app(&AtomicBool::new(false), &mut quiet()).unwrap();
        updates.wait(true).unwrap();
        let path = home.path().join("updates/1.1.0/new.exe");
        assert_eq!(updates.take_waiting().as_ref(), Some(&path));
        assert!(updates.take_waiting().is_none(), "only once");
        updates.wait(true).unwrap();
        fs::write(&path, "something else").unwrap();
        assert!(updates.take_waiting().is_none(), "it changed on the disk");
        assert_eq!(with(app, None, vec![]).view().app.unwrap().size, None, "a package of the system updates it");
        assert!(with(Version(1, 1, 0), Some("app"), vec![]).view().app.is_none());

        // An older list that was good once.
        let old = with(app, Some("app"), us.sign(&release("1.0.5")));
        assert_eq!(old.look(), Err(Problem::FileChanged));

        // A program goes in by itself, and the ones that did not change go beside it.
        let whisper =
            |updates: &Updates| updates.view().components.into_iter().find(|one| one.id == "whisper").unwrap();
        assert_eq!(whisper(&updates).available.as_deref(), Some("1.10.0"));
        assert!(
            updates.view().components.iter().filter(|one| one.available.is_some()).count() == 1,
            "the others are for another app"
        );
        assert_eq!(updates.find_programs(), shipped.path());
        updates.bring_component("whisper", &AtomicBool::new(false), &mut quiet()).unwrap();
        let programs = updates.find_programs();
        let read =
            |name: &str| fs::read_to_string(programs.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))).unwrap();
        assert_eq!(
            (read("cuebrook-worker").as_str(), read("cuebrook-ffmpeg").as_str()),
            ("a new whisper", "cuebrook-ffmpeg")
        );
        assert_eq!((whisper(&updates).installed.as_str(), whisper(&updates).available), ("1.10.0", None));
        assert!(!home.path().join("evil").exists() && !programs.join("evil").exists());
        assert!(updates.bring_component("llama", &AtomicBool::new(false), &mut quiet()).is_err());
        // Another version of the app has its own programs.
        assert_eq!(with(Version(1, 1, 0), Some("app"), vec![]).find_programs(), shipped.path());
        fs::write(programs.join(format!("cuebrook-voice{}", std::env::consts::EXE_SUFFIX)), "changed").unwrap();
        assert_eq!(updates.find_programs(), shipped.path(), "a program that is not what arrived is not used");
        let after = with(Version(1, 1, 0), Some("app"), vec![]);
        after.tidy();
        assert!(!home.path().join("components").exists() && !home.path().join("updates").exists());

        network.set_offline(true);
        assert!(!with(app, Some("app"), vec![]).is_due(), "offline is offline");
    }

    #[test]
    fn a_copy_without_a_key_updates_nothing() {
        let home = tempfile::tempdir().unwrap();
        let updates =
            Updates::with(home.path(), Arc::default(), Version(1, 0, 0), Some("app"), home.path(), None, String::new());
        assert_eq!(updates.look(), Err(Problem::NotSigned));
        assert!(!updates.view().signed && !updates.is_due());
    }
}
