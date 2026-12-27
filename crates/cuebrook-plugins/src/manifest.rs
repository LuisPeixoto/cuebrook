use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::{PluginError, Result};

/// The version of the conversation between the app and a plugin.
pub const PROTOCOL: u32 = 1;

/// What a plugin adds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Transcription,
    Translation,
    Speakers,
    Audio,
    Export,
    /// It answers what is asked about a text.
    Ai,
    /// It talks to a service of the internet, for one of the other kinds.
    Provider,
    /// It brings models for the engines of the app.
    Model,
}

/// What a person can allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Need {
    Texts,
    Sound,
    Output,
    Internet,
}

/// What a person allowed. It starts with nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Allowed {
    pub texts: bool,
    pub sound: bool,
    pub output: bool,
    pub internet: bool,
}

impl Allowed {
    pub fn has(self, need: Need) -> bool {
        match need {
            Need::Texts => self.texts,
            Need::Sound => self.sound,
            Need::Output => self.output,
            Need::Internet => self.internet,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl FromStr for Version {
    type Err = PluginError;
    fn from_str(text: &str) -> Result<Self> {
        let wrong = || PluginError::NotAPlugin(format!("\"{text}\" is not a version, such as 1.0.0"));
        let mut parts = text.split('.').map(|part| {
            // "01" and "+1" are numbers for Rust, and not for a version.
            let plain =
                !part.is_empty() && part.bytes().all(|c| c.is_ascii_digit()) && (part == "0" || !part.starts_with('0'));
            plain.then(|| part.parse().ok()).flatten()
        });
        let version = match (parts.next(), parts.next(), parts.next(), parts.next()) {
            (Some(Some(a)), Some(Some(b)), None, None) => Self(a, b, 0),
            (Some(Some(a)), Some(Some(b)), Some(Some(c)), None) => Self(a, b, c),
            _ => return Err(wrong()),
        };
        Ok(version)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// A file that an export plugin makes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Format {
    pub id: String,
    pub name: String,
    pub extension: String,
}

/// `plugin.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    /// Such as `com.example.final-cut`. It never changes.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub version: String,
    /// The oldest Cuebrook that it works with.
    pub cuebrook: String,
    pub protocol: u32,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub site: String,
    pub kinds: Vec<Kind>,
    #[serde(default)]
    pub needs: Vec<Need>,
    /// The only addresses that it can ask for, by HTTPS.
    #[serde(default)]
    pub hosts: Vec<String>,
    /// How the service calls its key. The person gives it to the app, and the plugin never sees it.
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub formats: Vec<Format>,
    /// Files of models inside the package, with what runs them: `.bin` for Whisper, `.gguf` for the ones of language.
    #[serde(default)]
    pub models: Vec<String>,
}

/// Letters that are safe as the name of a folder on every system.
pub fn valid_id(id: &str) -> bool {
    let part = |part: &str| {
        !part.is_empty()
            && part.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
            && !part.starts_with('-')
            && !part.ends_with('-')
    };
    // With a point, it is never one of the names that Windows keeps for itself, such as `con`.
    (5..=80).contains(&id.len())
        && id.contains('.')
        && id.split('.').all(part)
        && !matches!(id.split('.').next(), Some("con" | "prn" | "aux" | "nul"))
}

fn valid_host(host: &str) -> bool {
    let label = |label: &str| {
        !label.is_empty() && label.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    };
    // Never this computer or the ones beside it, that trust who is inside the network: a name has a point and is not a number.
    host.len() <= 200
        && host.contains('.')
        && host.split('.').all(label)
        && host.split('.').next_back().is_some_and(|last| last.bytes().any(|c| c.is_ascii_alphabetic()))
        && ![".local", ".localhost", ".internal", ".lan", ".home", ".arpa"].iter().any(|end| host.ends_with(end))
}

impl Manifest {
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let manifest: Self =
            serde_json::from_slice(bytes).map_err(|error| PluginError::NotAPlugin(format!("plugin.json: {error}")))?;
        manifest.check()?;
        Ok(manifest)
    }

    fn check(&self) -> Result<()> {
        let no = |why: &str| Err(PluginError::NotAPlugin(why.to_owned()));
        if !valid_id(&self.id) {
            return no("the id has to be as com.example.name, with small letters, numbers, points and hyphens");
        }
        let short = |text: &str, most: usize| text.chars().count() <= most && !text.chars().any(char::is_control);
        if self.name.trim().is_empty()
            || !short(&self.name, 60)
            || !short(&self.description, 200)
            || !short(&self.author, 100)
        {
            return no("the name, the description or the author is empty or too long");
        }
        if !self.site.is_empty() && !(self.site.starts_with("https://") && short(&self.site, 300)) {
            return no("the site has to start with https://");
        }
        self.version.parse::<Version>()?;
        self.cuebrook.parse::<Version>()?;
        if self.kinds.is_empty() {
            return no("it has no kind");
        }
        if !self.hosts.iter().all(|host| valid_host(host)) || self.hosts.len() > 20 {
            return no("a host has to be a public name, such as api.example.com, with no https:// and no path");
        }
        if self.hosts.is_empty() == self.needs.contains(&Need::Internet) {
            return no("the hosts and the need of the internet go together");
        }
        if self.key.as_ref().is_some_and(|key| key.trim().is_empty() || !short(key, 60))
            || (self.key.is_some() && self.hosts.is_empty())
        {
            return no("a key is for a service, and has a name");
        }
        let plain = |text: &str, most: usize| {
            !text.is_empty()
                && text.len() <= most
                && text.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        };
        if !self
            .formats
            .iter()
            .all(|one| plain(&one.id, 40) && plain(&one.extension, 12) && !one.name.is_empty() && short(&one.name, 60))
        {
            return no("a format needs an id, a name and an extension with no point");
        }
        if self.kinds.contains(&Kind::Export) == self.formats.is_empty() {
            return no("a plugin of export has formats, and only it");
        }
        let model = |name: &String| {
            name.strip_prefix("models/").is_some_and(|name| {
                (name.ends_with(".bin") || name.ends_with(".gguf"))
                    && name.len() <= 100
                    && name.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
                    && !name.starts_with('.')
            })
        };
        if !self.models.iter().all(model) || self.kinds.contains(&Kind::Model) == self.models.is_empty() {
            return no("a plugin of models has files in models/, that end with .bin or .gguf, and only it");
        }
        for kind in &self.kinds {
            for need in needs(*kind) {
                if !self.needs.contains(need) {
                    return Err(PluginError::NotAPlugin(
                        format!("a plugin of {kind:?} has to need {need:?}").to_lowercase(),
                    ));
                }
            }
        }
        Ok(())
    }

    /// It has code to run, and does not only bring files.
    pub fn runs(&self) -> bool {
        self.kinds.iter().any(|kind| *kind != Kind::Model)
    }

    /// It works with this app.
    pub fn fits(&self, app: Version) -> bool {
        self.protocol == PROTOCOL && self.cuebrook.parse::<Version>().is_ok_and(|oldest| oldest <= app)
    }
}

/// What each kind cannot work without.
pub(crate) fn needs(kind: Kind) -> &'static [Need] {
    match kind {
        Kind::Transcription | Kind::Speakers | Kind::Audio => &[Need::Sound],
        Kind::Translation | Kind::Ai => &[Need::Texts],
        Kind::Export => &[Need::Texts, Need::Output],
        Kind::Provider => &[Need::Internet],
        Kind::Model => &[],
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn manifest() -> Manifest {
        Manifest {
            id: "com.example.cut".into(),
            name: "Cut".into(),
            description: String::new(),
            version: "1.4.0".into(),
            cuebrook: "0.2.0".into(),
            protocol: PROTOCOL,
            author: "Margem".into(),
            site: String::new(),
            kinds: vec![Kind::Export],
            needs: vec![Need::Texts, Need::Output],
            hosts: Vec::new(),
            key: None,
            formats: vec![Format { id: "xml".into(), name: "XML".into(), extension: "xml".into() }],
            models: Vec::new(),
        }
    }

    #[test]
    fn a_manifest_with_a_mistake_is_refused() {
        assert!(manifest().check().is_ok());
        let with = |change: &dyn Fn(&mut Manifest)| {
            let mut one = manifest();
            change(&mut one);
            one.check()
        };
        type Change<'a> = &'a dyn Fn(&mut Manifest);
        let bad: [(&str, Change<'_>); 15] = [
            ("id with a path", &|one| one.id = "com.example/../../x".into()),
            ("id with two points", &|one| one.id = "com..example".into()),
            ("id of Windows", &|one| one.id = "con.example".into()),
            ("id with capitals", &|one| one.id = "com.Example.cut".into()),
            ("no name", &|one| one.name = " ".into()),
            ("version", &|one| one.version = "1".into()),
            ("version with a zero", &|one| one.version = "1.02.0".into()),
            ("site", &|one| one.site = "javascript:alert(1)".into()),
            ("export without output", &|one| one.needs = vec![Need::Texts]),
            ("internet without hosts", &|one| one.needs.push(Need::Internet)),
            ("this computer", &|one| {
                (one.hosts, one.needs) = (vec!["127.0.0.1".into()], [one.needs.clone(), vec![Need::Internet]].concat())
            }),
            ("the network of the house", &|one| {
                (one.hosts, one.needs) = (vec!["router.lan".into()], [one.needs.clone(), vec![Need::Internet]].concat())
            }),
            ("extension with a path", &|one| one.formats[0].extension = "../x".into()),
            ("a model without its kind", &|one| one.models = vec!["models/a.bin".into()]),
            ("a key without a service", &|one| one.key = Some("Key".into())),
        ];
        for (what, change) in bad {
            assert!(with(change).is_err(), "{what}");
        }
        let model = |name: &str| {
            with(&|one| {
                (one.kinds, one.formats, one.needs, one.models) = (vec![Kind::Model], vec![], vec![], vec![name.into()])
            })
        };
        assert!(model("models/radio-am.bin").is_ok());
        for name in ["models/../a.bin", "a.bin", "models/a.exe", "models/.bin", "models/sub/a.bin"] {
            assert!(model(name).is_err(), "{name}");
        }
    }

    #[test]
    fn a_plugin_of_a_newer_app_does_not_fit() {
        let one = Manifest { cuebrook: "1.2.0".into(), ..manifest() };
        assert!(!one.fits(Version(1, 1, 9)) && one.fits(Version(1, 2, 0)) && one.fits(Version(2, 0, 0)));
        assert!(!Manifest { protocol: PROTOCOL + 1, ..one }.fits(Version(9, 0, 0)));
        assert!("1.10.0".parse::<Version>().unwrap() > "1.9.9".parse().unwrap());
        assert!(serde_json::from_str::<Manifest>("{\"id\":\"x\"}").is_err());
    }
}
