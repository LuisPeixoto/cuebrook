use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Audio,
    Video,
    /// Only text: subtitles that came without their video.
    Text,
}

macro_rules! formats {
    ($($name:ident $kind:ident [$($extension:literal),+]),+ $(,)?) => {
        /// The seventeen formats of the requirements (ENT-001 to ENT-017).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum Format { $($name,)+ Subtitles }

        impl Format {
            /// The ones that have sound or picture.
            pub const ALL: &'static [Self] = &[$(Self::$name),+];

            pub fn kind(self) -> Kind {
                match self { $(Self::$name => Kind::$kind,)+ Self::Subtitles => Kind::Text }
            }

            pub fn extensions(self) -> &'static [&'static str] {
                match self { $(Self::$name => &[$($extension),+],)+ Self::Subtitles => &[] }
            }
        }
    };
}

formats! {
    Mp3 Audio ["mp3"],
    Wav Audio ["wav", "wave"],
    Flac Audio ["flac"],
    Aac Audio ["aac"],
    M4a Audio ["m4a"],
    Ogg Audio ["ogg", "oga"],
    Opus Audio ["opus"],
    Wma Audio ["wma"],
    Aiff Audio ["aiff", "aif", "aifc"],
    Mp4 Video ["mp4"],
    Mkv Video ["mkv", "mka"],
    Mov Video ["mov"],
    Avi Video ["avi"],
    Webm Video ["webm"],
    Mpeg Video ["mpeg", "mpg"],
    M4v Video ["m4v"],
    Ts Video ["ts", "mts", "m2ts"],
}

impl Format {
    /// The extension only says what is worth examining. What the file really is, the probe says.
    pub fn from_file_name(name: &str) -> Option<Self> {
        let (stem, extension) = name.rsplit_once('.')?;
        // "._clip.mp4" is what macOS leaves beside a file on a foreign disk; it holds no media.
        if stem.is_empty() || name.starts_with("._") {
            return None;
        }
        let extension = extension.to_ascii_lowercase();
        Self::ALL.iter().copied().find(|format| format.extensions().contains(&extension.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_nine_audio_and_eight_video_formats_and_no_shared_extension() {
        let audio = Format::ALL.iter().filter(|format| format.kind() == Kind::Audio).count();
        assert_eq!((audio, Format::ALL.len() - audio), (9, 8));
        let mut all: Vec<_> = Format::ALL.iter().flat_map(|format| format.extensions()).collect();
        let total = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), total);
    }

    #[test]
    fn the_name_of_the_file_says_the_format() {
        assert_eq!(Format::from_file_name("Entrevista 04, Tomás Reis.MP4"), Some(Format::Mp4));
        assert_eq!(Format::from_file_name("a.b.M2TS"), Some(Format::Ts));
        for other in ["notes.txt", "mp4", ".mp4", "._clip.mp4", "clip.", ""] {
            assert_eq!(Format::from_file_name(other), None, "{other:?}");
        }
    }
}
