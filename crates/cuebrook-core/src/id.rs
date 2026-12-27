use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::Refusal;

/// One type for each thing, so the id of a folder is never taken for the id of a project. They sort by creation.
macro_rules! ids {
    ($($name:ident),+) => {$(
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(Uuid);

        impl $name {
            #[allow(clippy::new_without_default, reason = "a new id is an event, not a default value")]
            pub fn new() -> Self {
                Self(Uuid::now_v7())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.hyphenated().fmt(f)
            }
        }

        impl FromStr for $name {
            type Err = Refusal;
            fn from_str(text: &str) -> Result<Self, Refusal> {
                Uuid::try_parse(text).map(Self).map_err(|_| Refusal::InvalidId)
            }
        }
    )+};
}

ids!(
    ProjectId,
    FolderId,
    TagId,
    MediaId,
    TrackId,
    LayerId,
    TaskId,
    SegmentId,
    SpeakerId,
    GlossaryId,
    TermId,
    SuggestionId
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_survives_being_written_and_refuses_anything_else() {
        let id = ProjectId::new();
        assert_eq!(id.to_string().parse(), Ok(id));
        for bad in ["", "..", "../../etc", "1"] {
            assert_eq!(bad.parse::<ProjectId>(), Err(Refusal::InvalidId), "{bad:?}");
        }
    }
}
