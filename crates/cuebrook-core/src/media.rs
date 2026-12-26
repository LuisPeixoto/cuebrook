use serde::{Deserialize, Serialize};

use crate::{Format, LayerId, MediaId, Millis, Moment, Name, ProjectId, TrackId};

/// What recognises a source file after it moves: SHA-256 of its size and of three pieces of it (docs/adr/0005-storage.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Signature(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioTrack {
    /// The position of the stream inside the file.
    pub stream: u32,
    pub codec: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub bits: Option<u16>,
    pub bit_rate: Option<u64>,
    pub language: Option<String>,
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoTrack {
    pub stream: u32,
    pub codec: String,
    pub width: u32,
    pub height: u32,
    /// Frames per second as a fraction, because 29.97 is really 30000/1001.
    pub frame_rate: Option<(u32, u32)>,
}

/// What was found inside a file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Probe {
    pub container: String,
    pub duration: Option<Millis>,
    pub audio: Vec<AudioTrack>,
    pub video: Option<VideoTrack>,
    pub protected: bool,
}

/// The answer to "can this file come in?", as the import screen shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Check {
    Ready,
    ChooseTrack,
    PictureOnly,
    Damaged,
    Protected,
}

impl Check {
    pub fn of(probe: &Probe) -> Self {
        match (probe.protected, probe.audio.len(), &probe.video) {
            (true, ..) => Self::Protected,
            (_, 0, None) => Self::Damaged,
            (_, 0, Some(_)) => Self::PictureOnly,
            (_, 1, _) => Self::Ready,
            _ => Self::ChooseTrack,
        }
    }

    pub fn can_import(self) -> bool {
        !matches!(self, Self::Damaged | Self::Protected)
    }
}

/// How far the working files of a media are. Only `Done` is trusted at the next opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Preparation {
    Waiting,
    Done,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Media {
    pub id: MediaId,
    pub project: ProjectId,
    pub name: Name,
    pub path: String,
    pub size: u64,
    pub modified: Moment,
    pub signature: Signature,
    pub format: Format,
    pub probe: Probe,
    /// The track that will be transcribed. The others stay in the project.
    pub chosen: Option<TrackId>,
    pub preparation: Preparation,
    pub created: Moment,
}

/// What a layer of text holds. Transcription, translations and subtitles are layers over the same media, so one never replaces another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayerKind {
    Transcript,
    Translation,
    Subtitles,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Layer {
    pub id: LayerId,
    pub media: MediaId,
    pub kind: LayerKind,
    pub language: String,
    /// The layer this one was made from.
    pub source: Option<LayerId>,
    /// Two translations into the same language are told apart by this.
    pub name: String,
    /// The model or the service that made it.
    pub engine: String,
    /// The one in use when its language has more than one.
    pub chosen: bool,
    pub created: Moment,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probe(audio: usize, video: bool, protected: bool) -> Probe {
        let track = AudioTrack {
            stream: 0,
            codec: "aac".into(),
            sample_rate: 48_000,
            channels: 1,
            bits: None,
            bit_rate: None,
            language: None,
            title: None,
        };
        let picture = VideoTrack { stream: 9, codec: "h264".into(), width: 1920, height: 1080, frame_rate: None };
        Probe {
            container: "mov".into(),
            duration: None,
            audio: vec![track; audio],
            video: video.then_some(picture),
            protected,
        }
    }

    #[test]
    fn each_file_gets_the_answer_of_the_import_screen() {
        for (audio, video, protected, expected, enters) in [
            (1, false, false, Check::Ready, true),
            (1, true, false, Check::Ready, true),
            (2, true, false, Check::ChooseTrack, true),
            (0, true, false, Check::PictureOnly, true),
            (0, false, false, Check::Damaged, false),
            (2, true, true, Check::Protected, false),
        ] {
            let check = Check::of(&probe(audio, video, protected));
            assert_eq!((check, check.can_import()), (expected, enters));
        }
    }
}
