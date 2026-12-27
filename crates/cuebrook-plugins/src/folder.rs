use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use crate::{Allowed, Manifest, Need, Package, PluginError, Result, Version, valid_id};

/// Failures in a row before a plugin is turned off.
const PATIENCE: u32 = 3;
const STATE: &str = "plugins.json";

/// The last time that a plugin failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trouble {
    /// Milliseconds since 1970.
    pub at: i64,
    pub why: String,
    /// It was turned off because of it.
    pub off: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct State {
    on: bool,
    allowed: Allowed,
    author: Option<String>,
    failures: u32,
    trouble: Option<Trouble>,
}

/// A plugin that is here.
#[derive(Debug, Clone, Serialize)]
pub struct Installed {
    #[serde(flatten)]
    pub manifest: Manifest,
    pub on: bool,
    pub allowed: Allowed,
    /// The key of who signed it.
    pub signer: Option<String>,
    /// It works with this version of the app.
    pub fits: bool,
    pub trouble: Option<Trouble>,
}

/// The folder of the plugins.
pub struct Plugins {
    dir: PathBuf,
    app: Version,
    state: Mutex<BTreeMap<String, State>>,
}

impl Plugins {
    /// A state that cannot be read is as if every plugin was just installed: off, and with nothing allowed.
    pub fn open(dir: &Path, app: Version) -> Self {
        let state = fs::read(dir.join(STATE)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self { dir: dir.to_owned(), app, state: Mutex::new(state.unwrap_or_default()) }
    }

    /// Where they are, for what is kept about them.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn state(&self) -> MutexGuard<'_, BTreeMap<String, State>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn save(&self, state: &BTreeMap<String, State>) -> Result<()> {
        fs::create_dir_all(&self.dir)?;
        let fresh = self.dir.join("plugins.new");
        fs::write(&fresh, serde_json::to_vec_pretty(state).map_err(|_| PluginError::Failed("the state".into()))?)?;
        Ok(fs::rename(fresh, self.dir.join(STATE))?)
    }

    fn home(&self, id: &str) -> Result<PathBuf> {
        // It names a folder, so it is checked again whatever its way here.
        if valid_id(id) { Ok(self.dir.join(id)) } else { Err(PluginError::NotFound) }
    }

    fn manifest(&self, id: &str) -> Result<Manifest> {
        let bytes = fs::read(self.home(id)?.join("plugin.json")).map_err(|error| match error.kind() {
            ErrorKind::NotFound => PluginError::NotFound,
            _ => error.into(),
        })?;
        let manifest = Manifest::read(&bytes)?;
        if manifest.id == id { Ok(manifest) } else { Err(PluginError::NotFound) }
    }

    fn view(&self, manifest: Manifest) -> Installed {
        let state = self.state().get(&manifest.id).cloned().unwrap_or_default();
        let fits = manifest.fits(self.app);
        Installed {
            on: state.on && fits,
            allowed: state.allowed,
            signer: state.author,
            fits,
            trouble: state.trouble,
            manifest,
        }
    }

    pub fn list(&self) -> Vec<Installed> {
        let entries = fs::read_dir(&self.dir).into_iter().flatten().flatten();
        let mut list: Vec<_> = entries
            .filter_map(|entry| self.manifest(entry.file_name().to_str()?).ok())
            .map(|manifest| self.view(manifest))
            .collect();
        list.sort_by_key(|one| (one.manifest.name.to_lowercase(), one.manifest.id.clone()));
        list
    }

    pub fn get(&self, id: &str) -> Result<Installed> {
        Ok(self.view(self.manifest(id)?))
    }

    /// Installs a file, or updates what is there. It starts off and with nothing allowed. An update keeps what a person chose, and what is new in it
    /// starts off too.
    pub fn install(&self, file: &Path) -> Result<Installed> {
        let package = Package::open(file)?;
        let id = package.manifest.id.clone();
        let home = self.home(&id)?;
        let before = self.manifest(&id).ok();
        if before.is_some() {
            // The first author is the one that counts. A plugin that nobody signed can be signed later.
            let known = self.state().get(&id).and_then(|state| state.author.clone());
            if known.is_some() && known != package.author {
                return Err(PluginError::OtherAuthor);
            }
        }
        // Written beside the old one, that only leaves when the new one is whole.
        let fresh = self.dir.join(format!(".new-{id}"));
        let clear = |path: &Path| match fs::remove_dir_all(path) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
        clear(&fresh)?;
        let package = match Package::unpack(file, &fresh) {
            Ok(package) => package,
            Err(error) => {
                let _ = clear(&fresh);
                return Err(error);
            }
        };
        clear(&home)?;
        fs::rename(&fresh, &home)?;
        {
            let mut all = self.state();
            let state = all.entry(id.clone()).or_default();
            state.author = package.author;
            (state.failures, state.trouble) = (0, None);
            let asked = |need: Need| {
                package.manifest.needs.contains(&need) && before.as_ref().is_some_and(|old| old.needs.contains(&need))
            };
            // Another address is another permission.
            let same =
                before.as_ref().is_some_and(|old| package.manifest.hosts.iter().all(|host| old.hosts.contains(host)));
            let old = state.allowed;
            state.allowed = Allowed {
                texts: old.texts && asked(Need::Texts),
                sound: old.sound && asked(Need::Sound),
                output: old.output && asked(Need::Output),
                internet: old.internet && asked(Need::Internet) && same,
            };
            state.on = state.on && package.manifest.fits(self.app);
            self.save(&all)?;
        }
        self.get(&id)
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        self.manifest(id)?;
        fs::remove_dir_all(self.home(id)?)?;
        let mut all = self.state();
        all.remove(id);
        self.save(&all)
    }

    pub fn turn(&self, id: &str, on: bool) -> Result<()> {
        if on && !self.manifest(id)?.fits(self.app) {
            return Err(PluginError::Incompatible);
        }
        let mut all = self.state();
        let state = all.entry(id.to_owned()).or_default();
        state.on = on;
        if on {
            (state.failures, state.trouble) = (0, None);
        }
        self.save(&all)
    }

    pub fn allow(&self, id: &str, allowed: Allowed) -> Result<()> {
        self.manifest(id)?;
        let mut all = self.state();
        all.entry(id.to_owned()).or_default().allowed = allowed;
        self.save(&all)
    }

    /// Where the code is, when it can run: it is on, and has what it needs.
    pub(crate) fn code(&self, id: &str) -> Result<(PathBuf, Installed)> {
        let one = self.get(id)?;
        if !one.fits {
            return Err(PluginError::Incompatible);
        }
        if !one.on {
            return Err(PluginError::NotFound);
        }
        if let Some(need) = one.manifest.needs.iter().find(|need| !one.allowed.has(**need)) {
            return Err(PluginError::NotAllowed(*need));
        }
        Ok((self.home(id)?.join("plugin.wasm"), one))
    }

    /// The files of models that the plugins bring, of the ones that are on.
    pub fn models(&self) -> Vec<PathBuf> {
        let on = self.list().into_iter().filter(|one| one.on);
        on.flat_map(|one| {
            let home = self.dir.join(&one.manifest.id);
            one.manifest.models.into_iter().map(move |name| home.join(name.trim_start_matches("models/")))
        })
        .collect()
    }

    /// Writes down how it went. Says whether the plugin was turned off now.
    pub(crate) fn went(&self, id: &str, answer: std::result::Result<(), &str>, now: i64) -> bool {
        let mut all = self.state();
        let state = all.entry(id.to_owned()).or_default();
        let off = match answer {
            Ok(()) if state.failures == 0 => return false,
            Ok(()) => {
                state.failures = 0;
                false
            }
            Err(why) => {
                state.failures += 1;
                let off = state.on && state.failures >= PATIENCE;
                state.on &= !off;
                state.trouble = Some(Trouble { at: now, why: why.chars().take(300).collect(), off });
                off
            }
        };
        let _ = self.save(&all);
        off
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::tests::manifest;
    use crate::package::tests::{EMPTY, folder};
    use crate::{Kind, new_key, pack};

    fn file(manifest: &Manifest, key: Option<&str>) -> (tempfile::TempDir, PathBuf) {
        let dir = folder(manifest, EMPTY);
        let out = dir.path().join("a.cueplugin");
        pack(dir.path(), &out, key).unwrap();
        (dir, out)
    }

    const APP: Version = Version(1, 0, 0);

    #[test]
    fn a_plugin_starts_off_and_an_update_never_gets_more_than_it_had() {
        let home = tempfile::tempdir().unwrap();
        let plugins = Plugins::open(home.path(), APP);
        let key = new_key().unwrap();
        let (_dir, first) = file(&manifest(), Some(&key));
        let one = plugins.install(&first).unwrap();
        assert!(!one.on && one.allowed == Allowed::default() && one.signer.is_some());
        let id = manifest().id;
        assert!(matches!(plugins.code(&id), Err(PluginError::NotFound)), "it is off");
        plugins.turn(&id, true).unwrap();
        assert!(matches!(plugins.code(&id), Err(PluginError::NotAllowed(Need::Texts))));
        plugins.allow(&id, Allowed { texts: true, sound: true, output: true, internet: true }).unwrap();
        assert!(plugins.code(&id).is_ok());

        let more = Manifest {
            version: "1.5.0".into(),
            needs: vec![Need::Texts, Need::Output, Need::Internet],
            hosts: vec!["api.example.com".into()],
            ..manifest()
        };
        for other in [None, Some(new_key().unwrap())] {
            let (_dir, second) = file(&more, other.as_deref());
            assert!(matches!(plugins.install(&second), Err(PluginError::OtherAuthor)));
        }
        let (_dir, second) = file(&more, Some(&key));
        let one = plugins.install(&second).unwrap();
        assert_eq!(one.manifest.version, "1.5.0");
        assert_eq!(one.allowed, Allowed { texts: true, output: true, ..Allowed::default() }, "the internet is new");
        assert!(matches!(plugins.code(&id), Err(PluginError::NotAllowed(Need::Internet))));

        let again = Plugins::open(home.path(), APP);
        assert!(again.get(&id).unwrap().on && again.list().len() == 1, "it is remembered");
        again.remove(&id).unwrap();
        assert!(again.list().is_empty() && matches!(again.remove(&id), Err(PluginError::NotFound)));
        assert!(matches!(again.remove("../../etc"), Err(PluginError::NotFound)));
    }

    #[test]
    fn one_that_does_not_fit_is_there_and_cannot_be_turned_on() {
        let home = tempfile::tempdir().unwrap();
        let plugins = Plugins::open(home.path(), APP);
        let (_dir, path) = file(&Manifest { cuebrook: "9.0.0".into(), ..manifest() }, None);
        let one = plugins.install(&path).unwrap();
        assert!(!one.fits && matches!(plugins.turn(&one.manifest.id, true), Err(PluginError::Incompatible)));
    }

    #[test]
    fn three_failures_in_a_row_turn_it_off_and_a_good_time_starts_again() {
        let home = tempfile::tempdir().unwrap();
        let plugins = Plugins::open(home.path(), APP);
        let (_dir, path) = file(&manifest(), None);
        let id = plugins.install(&path).unwrap().manifest.id;
        plugins.turn(&id, true).unwrap();
        assert!(!plugins.went(&id, Err("a"), 1) && !plugins.went(&id, Err("b"), 2) && !plugins.went(&id, Ok(()), 3));
        assert!(!plugins.went(&id, Err("a"), 4) && !plugins.went(&id, Err("b"), 5) && plugins.went(&id, Err("c"), 6));
        let one = plugins.get(&id).unwrap();
        assert_eq!((one.on, one.trouble), (false, Some(Trouble { at: 6, why: "c".into(), off: true })));
        plugins.turn(&id, true).unwrap();
        assert!(plugins.get(&id).unwrap().trouble.is_none());
    }

    #[test]
    fn the_models_of_a_plugin_are_only_seen_while_it_is_on() {
        let home = tempfile::tempdir().unwrap();
        let plugins = Plugins::open(home.path(), APP);
        let one = Manifest {
            kinds: vec![Kind::Model],
            formats: vec![],
            needs: vec![],
            models: vec!["models/radio.bin".into()],
            ..manifest()
        };
        let dir = folder(&one, EMPTY);
        fs::create_dir(dir.path().join("models")).unwrap();
        fs::write(dir.path().join("models/radio.bin"), "a model").unwrap();
        let out = dir.path().join("a.cueplugin");
        pack(dir.path(), &out, None).unwrap();
        plugins.install(&out).unwrap();
        assert!(plugins.models().is_empty());
        plugins.turn(&one.id, true).unwrap();
        assert_eq!(fs::read_to_string(&plugins.models()[0]).unwrap(), "a model");
    }
}
