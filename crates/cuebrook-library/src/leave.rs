//! What stays in the computer when the app leaves. Only what the app made is ever erased: the originals are not in its folder, and what it does not know there stays.

use std::fs;
use std::path::Path;

use cuebrook_plugins::Plugins;
use cuebrook_providers::{Service, Vault};
use cuebrook_storage::Store;
use serde::{Deserialize, Serialize};

use crate::project::size_of;
use crate::{Library, Result};

/// What the person wants to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keep {
    pub projects: bool,
    /// Glossaries, styles, keys of the keyboard, plugins and the other choices.
    pub choices: bool,
    pub models: bool,
    /// The keys of the services, in the keychain.
    pub keys: bool,
}

/// How much each part takes.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Parts {
    pub projects: u64,
    pub choices: u64,
    pub models: u64,
    /// What always goes: logs, updates and what was being made.
    pub rest: u64,
}

const CHOICES: [&str; 8] = [
    "settings.json",
    "providers.json",
    "acceleration.json",
    "automation.json",
    "backup.json",
    "updates.json",
    "plugins",
    "treatments.json",
];
const PROJECTS: [&str; 4] = ["projects", "sealed", "backups", "recordings"];
const REST: [&str; 5] = ["temporary", "temporary-cli", "updates", "components", "logs"];
const DATABASE: [&str; 3] = ["library.db", "library.db-wal", "library.db-shm"];

fn erase(path: &Path) -> Result<()> {
    let gone = if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) };
    match gone {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

/// The copies of a library that was replaced, and of what it had closed.
fn is_old(name: &str) -> bool {
    name.starts_with("library.damaged-") || name.starts_with("sealed-before")
}

impl Library {
    pub fn parts(&self) -> Parts {
        let size = |names: &[&str]| names.iter().map(|name| size_of(&self.dir.join(name))).sum::<u64>();
        let file = |names: &[&str]| -> u64 {
            names
                .iter()
                .filter_map(|name| fs::metadata(self.dir.join(name)).ok())
                .filter(|one| one.is_file())
                .map(|one| one.len())
                .sum()
        };
        Parts {
            projects: size(&PROJECTS) + file(&DATABASE),
            choices: size(&["plugins"]) + file(&CHOICES),
            models: size(&["models"]),
            rest: size(&REST),
        }
    }
}

/// Erases what does not stay. The library has to be closed.
pub fn leave(dir: &Path, keep: Keep, vault: &Vault) -> Result<()> {
    if !keep.keys {
        for service in Service::ALL {
            let _ = vault.remove(service);
        }
        let plugins = Plugins::open(&dir.join("plugins"), cuebrook_plugins::Version(0, 0, 0));
        for plugin in plugins.list().iter().filter(|one| one.manifest.key.is_some()) {
            let _ = vault.remove_secret(&format!("plugin:{}", plugin.manifest.id));
        }
        let _ = vault.remove_secret("local-api");
    }
    let all = |names: &[&str]| names.iter().try_for_each(|name| erase(&dir.join(name)));
    all(&REST)?;
    if !keep.models {
        all(&["models"])?;
    }
    if !keep.projects {
        all(&PROJECTS)?;
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            if is_old(&entry.file_name().to_string_lossy()) {
                erase(&entry.path())?;
            }
        }
    }
    if !keep.choices {
        all(&CHOICES)?;
    }
    match (keep.projects, keep.choices) {
        (false, false) => all(&DATABASE)?,
        // The two live in the same file, so the part that does not stay is taken out of it.
        (true, true) => {}
        (projects, _) if dir.join(DATABASE[0]).is_file() => Store::open(dir)?.leave_only(projects)?,
        _ => {}
    }
    if !keep.projects && !keep.choices {
        erase(&dir.join("library.lock"))?;
    }
    // Only when nothing is left in it.
    let _ = fs::remove_dir(dir);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use cuebrook_core::{Glossary, GlossaryId, Moment, Name};
    use cuebrook_storage::NewProject;

    use super::*;
    use crate::Journal;

    fn home() -> tempfile::TempDir {
        let home = tempfile::tempdir().unwrap();
        let library = Library::open(home.path(), None, Arc::new(Journal::open(home.path(), "test")), |_| {}).unwrap();
        let new = NewProject { name: Name::new("Rio").unwrap(), folder: None };
        library.store().create_project(&new, Moment(0)).unwrap();
        let glossary = Glossary { id: GlossaryId::new(), name: "Nomes".into(), projects: vec![], terms: vec![] };
        library.save_glossary(&glossary).unwrap();
        drop(library);
        for name in [
            "models/a.bin",
            "projects/a/b/wave",
            "sealed/a.age",
            "plugins/x/plugin.json",
            "components/a",
            "notes of a person.txt",
        ] {
            let path = home.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "1234").unwrap();
        }
        fs::write(home.path().join("settings.json"), "{}").unwrap();
        home
    }

    fn there(home: &Path) -> Vec<String> {
        let mut names: Vec<_> =
            fs::read_dir(home).unwrap().map(|one| one.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    #[test]
    fn what_a_person_keeps_stays_and_what_is_not_ours_is_never_erased() {
        let vault = Vault::named("Cuebrook test that has nothing");
        let keep = |projects, choices, models| Keep { projects, choices, models, keys: true };
        let one = home();
        leave(one.path(), keep(false, false, false), &vault).unwrap();
        assert_eq!(there(one.path()), ["notes of a person.txt"]);

        let one = home();
        leave(one.path(), keep(true, true, true), &vault).unwrap();
        assert_eq!(
            there(one.path()),
            [
                "library.db",
                "library.lock",
                "models",
                "notes of a person.txt",
                "plugins",
                "projects",
                "sealed",
                "settings.json"
            ]
        );

        for (projects, choices) in [(true, false), (false, true)] {
            let one = home();
            leave(one.path(), keep(projects, choices, false), &vault).unwrap();
            let store = Store::open(one.path()).unwrap();
            assert_eq!(
                (store.projects().unwrap().len(), store.glossaries().unwrap().len()),
                (usize::from(projects), usize::from(choices))
            );
            assert_eq!(
                (one.path().join("settings.json").exists(), one.path().join("sealed").exists()),
                (choices, projects)
            );
        }
    }
}
