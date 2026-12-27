//! The domain and the rules of Cuebrook. Nothing here opens a file, a connection or a window.

pub mod compare;
pub mod edit;
mod error;
pub mod find;
mod format;
mod id;
mod library;
mod media;
mod speech;
mod text;
mod time;
pub mod treat;
pub mod voices;

pub use error::Refusal;
pub use format::{Format, Kind};
pub use id::{FolderId, GlossaryId, LayerId, MediaId, ProjectId, SegmentId, SpeakerId, TagId, TaskId, TermId, TrackId};
pub use library::{Folder, Name, Project, Shelf, Tag, TagColor, check_move};
pub use media::{AudioTrack, Check, Layer, LayerKind, Media, Preparation, Probe, Signature, VideoTrack};
pub use speech::{Passage, TaskState, Word};
pub use text::{Glossary, Origin, Role, Rule, Segment, Speaker, Term, base_language, language_name};
pub use time::{BIN_DAYS, Millis, Moment};
pub use treat::{TimeMap, Treatment};
pub use voices::{Together, Turn};
