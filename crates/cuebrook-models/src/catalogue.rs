use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

/// What a model is for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelKind {
    #[default]
    Speech,
    Translation,
    /// It reads and writes what is asked: summaries, reviews, and translations too.
    Language,
    /// It tells one voice from another.
    Voices,
    /// It separates what is in a sound.
    Sound,
    /// It says a text.
    Speaking,
    /// It knows what a text means, to find it without its words.
    Meaning,
}

/// One of the files of a model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub file: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub file: String,
    /// The address has the revision, so the file there never changes.
    pub url: String,
    pub size: u64,
    pub sha256: String,
    /// What it takes while it works, in bytes.
    pub memory: u64,
    /// From one to six, to put them in order.
    pub accuracy: u8,
    /// None is about a hundred, and every one that the app offers.
    pub languages: Option<Vec<String>>,
    pub licence: String,
    pub version: String,
    #[serde(default)]
    pub kind: ModelKind,
    /// How the program of its kind has to talk with it.
    #[serde(default)]
    pub family: String,
    /// For a model of many files, all of them, and the first is `file`. Its size is the one of all together.
    #[serde(default, skip_serializing)]
    pub parts: Vec<Part>,
}

impl Model {
    pub fn files(&self) -> Vec<Part> {
        if !self.parts.is_empty() {
            return self.parts.clone();
        }
        let (file, url, sha256) = (self.file.clone(), self.url.clone(), self.sha256.clone());
        vec![Part { file, url, size: self.size, sha256 }]
    }
}

/// The models the app offers. It ships with the app: reading it opens no connection.
pub fn catalogue() -> &'static [Model] {
    static ALL: LazyLock<Vec<Model>> =
        LazyLock::new(|| serde_json::from_str(include_str!("../catalogue.json")).expect("the tests read it"));
    &ALL
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn every_model_is_pinned_and_unique() {
        let mut seen = HashSet::new();
        for model in catalogue() {
            assert!(seen.insert(model.id.clone()), "{}", model.id);
            for part in model.files() {
                assert!(seen.insert(part.file.clone()), "{}", part.file);
                assert!(part.sha256.len() == 64 && part.sha256.chars().all(|c| c.is_ascii_hexdigit()), "{}", part.file);
                let revision = part.url.split("/resolve/").nth(1).unwrap().split('/').next().unwrap();
                assert!(part.url.starts_with("https://") && revision.len() == 40, "{} is not pinned", part.file);
                assert!(!part.file.contains(['/', '\\']), "{}", part.file);
            }
            assert_eq!(model.files()[0].file, model.file);
            assert_eq!(model.files().iter().map(|part| part.size).sum::<u64>(), model.size, "{}", model.id);
            assert!(model.memory > model.size / 2, "{}", model.id);
        }
        assert!(catalogue().len() >= 8);
    }
}
