use std::fmt;
use std::fs::File;
use std::path::Path;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::units::Time;
use symphonia::default::{get_codecs, get_probe};

/// The light copy has one channel, with this many samples in a second.
pub const RATE: u32 = 16_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundError {
    /// The light copy is not there, or is not one.
    Missing,
    /// The computer has no place to play a sound.
    NoDevice,
    /// The system did not let the app hear.
    NotAllowed,
}

impl fmt::Display for SoundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SoundError {}

/// Reads a sound from any moment, a block at a time.
pub struct Source {
    reader: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track: u32,
    /// What comes before the moment that was asked, inside its block.
    skip: usize,
}

impl Source {
    pub fn open(path: &Path) -> Result<Self, SoundError> {
        let file = File::open(path).map_err(|_| SoundError::Missing)?;
        let stream = MediaSourceStream::new(Box::new(file), Default::default());
        let found = get_probe()
            .format(&Default::default(), stream, &Default::default(), &Default::default())
            .map_err(|_| SoundError::Missing)?;
        let reader = found.format;
        let track = reader.default_track().ok_or(SoundError::Missing)?;
        let parameters = &track.codec_params;
        if parameters.sample_rate != Some(RATE) || parameters.channels.is_none_or(|channels| channels.count() != 1) {
            return Err(SoundError::Missing);
        }
        let decoder = get_codecs().make(parameters, &DecoderOptions::default()).map_err(|_| SoundError::Missing)?;
        Ok(Self { track: track.id, reader, decoder, skip: 0 })
    }

    /// Goes to a moment, in milliseconds. After the end there is nothing.
    pub fn seek(&mut self, at: u64) {
        #[allow(clippy::cast_precision_loss, reason = "a part of a second")]
        let time = Time::new(at / 1_000, (at % 1_000) as f64 / 1_000.0);
        let to = SeekTo::Time { time, track_id: Some(self.track) };
        self.skip = match self.reader.seek(SeekMode::Accurate, to) {
            Ok(place) => usize::try_from(place.required_ts.saturating_sub(place.actual_ts)).unwrap_or(0),
            Err(_) => usize::MAX,
        };
        self.decoder.reset();
    }

    /// The next block, from −1 to 1. None is the end.
    pub fn block(&mut self) -> Option<Vec<f32>> {
        if self.skip == usize::MAX {
            return None;
        }
        loop {
            let packet = self.reader.next_packet().ok()?;
            let block = match self.decoder.decode(&packet) {
                Ok(block) => block,
                // One bad block is a click, and not the end of the sound.
                Err(Error::DecodeError(_)) => continue,
                Err(_) => return None,
            };
            let mut samples = SampleBuffer::<f32>::new(block.capacity() as u64, *block.spec());
            samples.copy_interleaved_ref(block);
            let list = samples.samples();
            let skip = self.skip.min(list.len());
            self.skip -= skip;
            if skip < list.len() {
                return Some(list[skip..].to_vec());
            }
        }
    }
}
