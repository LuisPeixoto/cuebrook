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
            assert!(seen.insert(&model.id) && seen.insert(&model.file), "{}", model.id);
            assert!(model.sha256.len() == 64 && model.sha256.chars().all(|c| c.is_ascii_hexdigit()), "{}", model.id);
            let revision = model.url.split("/resolve/").nth(1).unwrap().split('/').next().unwrap();
            assert!(model.url.starts_with("https://") && revision.len() == 40, "{} is not pinned", model.id);
            assert!(!model.file.contains(['/', '\\']) && model.memory > model.size / 2, "{}", model.id);
        }
        assert!(catalogue().len() >= 8);
    }
}
