use std::collections::HashSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{FolderId, Moment, ProjectId, Refusal, TagId};

/// The name of a project, a folder, a tag or a media: trimmed, never empty, short enough for a list.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Name(String);

impl Name {
    pub const MAX: usize = 200;

    pub fn new(text: &str) -> Result<Self, Refusal> {
        let text = text.trim();
        if text.is_empty() {
            return Err(Refusal::NameEmpty);
        }
        if text.chars().count() > Self::MAX {
            return Err(Refusal::NameTooLong);
        }
        if text.chars().any(char::is_control) {
            return Err(Refusal::NameHasControlCharacters);
        }
        Ok(Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Name {
    type Error = Refusal;
    fn try_from(text: String) -> Result<Self, Refusal> {
        Self::new(&text)
    }
}

impl From<Name> for String {
    fn from(name: Name) -> Self {
        name.0
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub id: FolderId,
    pub parent: Option<FolderId>,
    pub name: Name,
}

/// The colours a tag can have, by the names of the design system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TagColor {
    Neutral,
    Red,
    Blue,
    Green,
    Amber,
    Purple,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    pub id: TagId,
    pub name: Name,
    pub color: TagColor,
}

/// Where a project is. One that leaves the bin goes back to where it was before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "shelf")]
pub enum Shelf {
    Active,
    Archived,
    Bin { since: Moment },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: ProjectId,
    pub folder: Option<FolderId>,
    pub name: Name,
    pub description: String,
    /// The main language, as a BCP 47 tag. Empty until someone says it.
    pub language: Option<String>,
    pub favorite: bool,
    pub shelf: Shelf,
    pub created: Moment,
    pub changed: Moment,
    pub tags: Vec<TagId>,
}

/// A folder can go anywhere but inside itself or inside one of its own.
pub fn check_move(folders: &[Folder], moving: FolderId, to: Option<FolderId>) -> Result<(), Refusal> {
    let mut seen = HashSet::new();
    let mut next = to;
    while let Some(id) = next {
        // A repeated folder is a circle that was already in the data; it is refused instead of followed for ever.
        if id == moving || !seen.insert(id) {
            return Err(Refusal::FolderInsideItself);
        }
        next = folders.iter().find(|folder| folder.id == id).and_then(|folder| folder.parent);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_trimmed_and_never_empty_long_or_broken() {
        assert_eq!(Name::new("  Documentário do rio ").unwrap().as_str(), "Documentário do rio");
        assert_eq!(Name::new(" \t "), Err(Refusal::NameEmpty));
        assert_eq!(Name::new("a\nb"), Err(Refusal::NameHasControlCharacters));
        assert!(Name::new(&"ã".repeat(Name::MAX)).is_ok(), "it counts characters, not bytes");
        assert_eq!(Name::new(&"a".repeat(Name::MAX + 1)), Err(Refusal::NameTooLong));
        assert!(serde_json::from_str::<Name>("\"\"").is_err(), "the interface cannot go around the rule");
    }

    #[test]
    fn a_folder_never_goes_inside_itself() {
        let folder = |parent| Folder { id: FolderId::new(), parent, name: Name::new("f").unwrap() };
        let top = folder(None);
        let middle = folder(Some(top.id));
        let deep = folder(Some(middle.id));
        let other = folder(None);
        let all = [top.clone(), middle.clone(), deep.clone(), other.clone()];
        for to in [top.id, middle.id, deep.id] {
            assert_eq!(check_move(&all, top.id, Some(to)), Err(Refusal::FolderInsideItself));
        }
        assert_eq!(check_move(&all, middle.id, Some(other.id)), Ok(()));
        assert_eq!(check_move(&all, deep.id, None), Ok(()));
    }

    #[test]
    fn a_circle_already_in_the_data_does_not_hang() {
        let (a, b) = (FolderId::new(), FolderId::new());
        let name = Name::new("f").unwrap();
        let all = [Folder { id: a, parent: Some(b), name: name.clone() }, Folder { id: b, parent: Some(a), name }];
        assert!(check_move(&all, FolderId::new(), Some(a)).is_err());
    }
}
