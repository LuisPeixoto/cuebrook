//! The list of plugins that anyone can propose to the project, and how one of them comes here. It is only read when a person asks.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use cuebrook_network::{Network, Purpose};
use cuebrook_plugins::{Kind, Version, valid_id};
use serde::{Deserialize, Serialize};

use crate::fetch::{self, Promise};
use crate::{Extensions, PluginView, Problem, Result};

/// The list lives in the repository, where everyone sees what enters it.
pub const LIST: &str = "https://raw.githubusercontent.com/LuisPeixoto/cuebrook/main/plugins/index.json";
/// More than this is a model, and it does not come in a plugin of the list.
const LARGEST: u64 = 2 << 30;

/// A plugin of the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub version: String,
    /// The oldest Cuebrook that it works with.
    pub cuebrook: String,
    #[serde(default)]
    pub author: String,
    pub kinds: Vec<Kind>,
    #[serde(flatten)]
    pub file: Promise,
}

impl Offer {
    fn is_good(&self) -> bool {
        valid_id(&self.id)
            && self.version.parse::<Version>().is_ok()
            && self.cuebrook.parse::<Version>().is_ok()
            && self.file.size <= LARGEST
            && self.name.chars().count() <= 80
    }
}

impl Extensions {
    fn list_file(&self) -> PathBuf {
        self.plugins.dir().join("list.json")
    }

    /// The list, as it was the last time that someone asked for it. None when nobody did.
    pub fn offers(&self) -> Option<Vec<Offer>> {
        serde_json::from_slice(&fs::read(self.list_file()).ok()?).ok()
    }

    /// Asks for the list. The address is another one only in the tests.
    pub fn ask_offers(&self, network: &Network, url: &str) -> Result<Vec<Offer>> {
        let text = fetch::text(network, url, Purpose::PluginFile)?;
        let list: Vec<serde_json::Value> =
            serde_json::from_str(&text).map_err(|_| Problem::Unexpected("plugins: the list".into()))?;
        // One that this version does not understand does not hide the others.
        let list: Vec<Offer> =
            list.into_iter().filter_map(|one| serde_json::from_value(one).ok()).filter(Offer::is_good).collect();
        fs::create_dir_all(self.plugins.dir())?;
        fs::write(self.list_file(), serde_json::to_vec(&list).unwrap_or_default())?;
        Ok(list)
    }

    /// Brings a plugin of the list, or its new version. It starts as any other: off, and with nothing allowed.
    pub fn bring(&self, network: &Network, id: &str) -> Result<PluginView> {
        let offer = self.offers().unwrap_or_default().into_iter().find(|one| one.id == id).ok_or(Problem::NotFound)?;
        let file = self.plugins.dir().join(format!(".arriving-{id}"));
        fetch::file(network, &offer.file, Purpose::PluginFile, &file, &AtomicBool::new(false), &mut |_| {})?;
        // What is inside says who it is, and the list can only promise one.
        let answer = match cuebrook_plugins::Package::open(&file) {
            Ok(package) if package.manifest.id == id => self.install(&file),
            Ok(_) => Err(Problem::FileChanged),
            Err(error) => Err(error.into()),
        };
        let _ = fs::remove_file(file);
        answer
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use cuebrook_plugins::{Format, Manifest, Need, PROTOCOL, Plugins, pack};
    use cuebrook_providers::Vault;

    use super::*;
    use crate::fetch::tests::{promise, serve};

    fn packed(id: &str, version: &str) -> Vec<u8> {
        let dir = tempfile::tempdir().unwrap();
        let manifest = Manifest {
            id: id.into(),
            name: "One".into(),
            description: String::new(),
            version: version.into(),
            cuebrook: "0.1.0".into(),
            protocol: PROTOCOL,
            author: String::new(),
            site: String::new(),
            kinds: vec![Kind::Export],
            needs: vec![Need::Texts, Need::Output],
            hosts: vec![],
            key: None,
            formats: vec![Format { id: "x".into(), name: "X".into(), extension: "x".into() }],
            models: vec![],
        };
        fs::write(dir.path().join("plugin.json"), serde_json::to_vec(&manifest).unwrap()).unwrap();
        fs::write(dir.path().join("plugin.wasm"), b"\0asm\x01\0\0\0").unwrap();
        pack(dir.path(), &dir.path().join("a.cueplugin"), None).unwrap();
        fs::read(dir.path().join("a.cueplugin")).unwrap()
    }

    #[test]
    fn a_plugin_of_the_list_comes_only_when_it_is_the_one_that_it_says() {
        let (good, other) = (packed("com.example.one", "1.1.0"), packed("com.example.other", "1.0.0"));
        let address = serve([("/one".to_owned(), good.clone()), ("/other".to_owned(), other.clone())].into());
        let entry = |id: &str, file: Promise| {
            serde_json::json!({ "id": id, "name": "One", "version": "1.1.0", "cuebrook": "0.1.0", "kinds": ["export"],
                "url": file.url, "size": file.size, "sha256": file.sha256 })
        };
        let list = serde_json::json!([
            entry("com.example.one", promise(&address, "/one", &good)),
            entry("com.example.false", promise(&address, "/other", &other)),
            entry("com.example.changed", Promise { sha256: "00".repeat(32), ..promise(&address, "/one", &good) }),
            entry("../../etc", promise(&address, "/one", &good)),
            { "id": "com.example.future", "kinds": ["dreams"] },
        ]);
        let place = serve([("/list".to_owned(), serde_json::to_vec(&list).unwrap())].into());
        let (home, network) = (tempfile::tempdir().unwrap(), Arc::new(Network::default()));
        let plugins = Arc::new(Plugins::open(&home.path().join("plugins"), Version(1, 0, 0)));
        let all =
            Extensions::new(Arc::clone(&plugins), PathBuf::new(), Arc::clone(&network), Vault::named("Cuebrook test"));
        assert!(all.offers().is_none());
        let offers = all.ask_offers(&network, &format!("{place}/list")).unwrap();
        assert_eq!(offers.len(), 3, "what is not understood is left out");
        assert_eq!(all.offers(), Some(offers), "it is kept for the next time");
        let one = all.bring(&network, "com.example.one").unwrap();
        assert_eq!((one.plugin.manifest.version.as_str(), one.plugin.on), ("1.1.0", false));
        for bad in ["com.example.false", "com.example.changed"] {
            assert_eq!(all.bring(&network, bad).unwrap_err(), Problem::FileChanged, "{bad}");
        }
        assert_eq!(all.bring(&network, "com.example.nothing").unwrap_err(), Problem::NotFound);
        assert_eq!(plugins.list().len(), 1);
        network.set_offline(true);
        assert_eq!(all.ask_offers(&network, LIST), Err(Problem::Offline));
    }
}
