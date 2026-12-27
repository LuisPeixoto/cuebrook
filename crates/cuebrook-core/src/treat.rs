//! What can be done to a sound, and the map between the sound that comes out and the original. Nothing here touches a file.

use serde::{Deserialize, Serialize};

/// The middle of each band of the equaliser, in hertz.
pub const BANDS: [u32; 7] = [60, 200, 500, 1_000, 3_000, 8_000, 14_000];

/// How the silence is taken out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Silence {
    /// Only the ones longer than this, in milliseconds.
    pub over: u64,
    /// What stays of each one, so the speech can breathe.
    pub rest: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channels {
    #[default]
    Keep,
    Mono,
    Stereo,
}

/// The volume of what was separated, in decibels. `None` is silence.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stems {
    pub voice: Option<f32>,
    pub rest: Option<f32>,
}

/// What a person chose. Every part is off by default, and then the sound is the original.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Treatment {
    /// How much of the noise goes, from 1 to 100.
    pub noise: Option<u8>,
    pub reverb: bool,
    /// Voice and everything else apart, each one with its volume.
    pub stems: Option<Stems>,
    pub silence: Option<Silence>,
    /// The volume of the whole, in LUFS.
    pub loudness: Option<f32>,
    pub gain: Option<f32>,
    /// In decibels, one for each of [`BANDS`].
    pub equalizer: Option<[f32; 7]>,
    pub speed: Option<f32>,
    /// In half tones.
    pub pitch: Option<i8>,
    pub channels: Channels,
    /// What a person took out by hand, in milliseconds of the original.
    pub cuts: Vec<(u64, u64)>,
    /// A plugin that the sound goes through, before everything else.
    pub plugin: Option<String>,
}

impl Treatment {
    /// The same choice with every number inside what the filters accept. It can come from a file of someone else.
    pub fn tidy(mut self) -> Self {
        let near =
            |value: f32, from: f32, to: f32| if value.is_finite() { value.clamp(from, to) } else { from.max(0.0) };
        self.noise = self.noise.map(|value| value.clamp(1, 100));
        self.stems = self.stems.map(|stems| Stems {
            voice: stems.voice.map(|value| near(value, -60.0, 12.0)),
            rest: stems.rest.map(|value| near(value, -60.0, 12.0)),
        });
        self.silence = self.silence.map(|one| Silence {
            over: one.over.clamp(200, 60_000),
            rest: one.rest.min(one.over.clamp(200, 60_000) / 2),
        });
        self.loudness = self.loudness.map(|value| near(value, -40.0, -8.0));
        self.gain = self.gain.map(|value| near(value, -30.0, 30.0));
        self.equalizer = self.equalizer.map(|bands| bands.map(|value| near(value, -12.0, 12.0)));
        self.speed = self.speed.map(|value| near(value, 0.5, 2.0));
        self.pitch = self.pitch.map(|value| value.clamp(-12, 12));
        self.cuts.truncate(10_000);
        self.cuts = joined(self.cuts);
        self
    }

    /// The sound comes out as it went in.
    pub fn is_nothing(&self) -> bool {
        *self == Self::default()
    }

    /// Every moment stays where it was, so the picture of a video can go with it.
    pub fn keeps_time(&self) -> bool {
        self.silence.is_none() && self.cuts.is_empty() && self.speed.is_none_or(|speed| (speed - 1.0).abs() < 0.001)
    }

    /// How many decibels of noise can go. Zero is all of it.
    pub fn noise_limit(&self) -> Option<u8> {
        self.noise.map(|amount| if amount >= 95 { 0 } else { 4 + amount / 3 })
    }

    /// What leaves the sound: the silences that are long, less what stays of each one, and what a person took out.
    pub fn removed(&self, silences: &[(u64, u64)]) -> Vec<(u64, u64)> {
        let long = self.silence.into_iter().flat_map(|how| {
            silences
                .iter()
                .filter(move |(from, to)| to.saturating_sub(*from) >= how.over)
                .map(move |(from, to)| (from + how.rest / 2, to - (how.rest - how.rest / 2)))
        });
        joined(long.chain(self.cuts.iter().copied()).collect())
    }
}

/// The same stretches in order, with the ones that touch as one and without the empty ones.
fn joined(mut list: Vec<(u64, u64)>) -> Vec<(u64, u64)> {
    list.retain(|(from, to)| from < to);
    list.sort_unstable();
    let mut out: Vec<(u64, u64)> = Vec::with_capacity(list.len());
    for (from, to) in list {
        match out.last_mut() {
            Some(last) if from <= last.1 => last.1 = last.1.max(to),
            _ => out.push((from, to)),
        }
    }
    out
}

/// A stretch that stayed, and where it begins in the sound without the cuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    pub from: u64,
    pub to: u64,
    pub at: u64,
}

/// Where each moment of a treated sound is in the original. The text and the subtitles are always in the time of the original, so the
/// video never has to change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeMap {
    pub pieces: Vec<Piece>,
    /// In thousandths: 1000 is the speed of the original.
    pub speed: u32,
}

impl TimeMap {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "the speed goes from a half to two")]
    pub fn new(length: u64, removed: &[(u64, u64)], speed: f32) -> Self {
        let mut pieces = Vec::with_capacity(removed.len() + 1);
        let (mut from, mut at) = (0, 0);
        for (start, end) in joined(removed.to_vec()) {
            let (start, end) = (start.min(length), end.min(length));
            if start > from {
                pieces.push(Piece { from, to: start, at });
                at += start - from;
            }
            from = end.max(from);
        }
        if from < length {
            pieces.push(Piece { from, to: length, at });
        }
        Self { pieces, speed: ((speed.clamp(0.5, 2.0) * 1000.0).round() as u32).max(1) }
    }

    /// How long the treated sound is.
    pub fn length(&self) -> u64 {
        self.pieces.last().map_or(0, |last| self.shorter(last.at + last.to - last.from))
    }

    fn shorter(&self, time: u64) -> u64 {
        time * 1000 / u64::from(self.speed)
    }

    /// From a moment of the treated sound to the one of the original.
    pub fn original(&self, time: u64) -> u64 {
        let time = time * u64::from(self.speed) / 1000;
        let at = self.pieces.partition_point(|piece| piece.at <= time);
        self.pieces
            .get(at.saturating_sub(1))
            .map_or(0, |piece| (piece.from + time.saturating_sub(piece.at)).min(piece.to))
    }

    /// The end of something. Where two pieces meet, the moment is the end of the first and not the start of the second, or a word before a
    /// silence would last until after it.
    pub fn original_end(&self, time: u64) -> u64 {
        let time = time * u64::from(self.speed) / 1000;
        let at = self.pieces.partition_point(|piece| piece.at < time);
        self.pieces
            .get(at.saturating_sub(1))
            .map_or(0, |piece| (piece.from + time.saturating_sub(piece.at)).min(piece.to))
    }

    /// From a moment of the original to the one of the treated sound. What was removed is where the next piece begins.
    pub fn treated(&self, time: u64) -> u64 {
        let at = self.pieces.partition_point(|piece| piece.to <= time);
        match self.pieces.get(at) {
            Some(piece) => self.shorter(piece.at + time.saturating_sub(piece.from)),
            None => self.length(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_goes_and_comes_back_through_the_cuts() {
        let map = TimeMap::new(10_000, &[(2_000, 4_000), (3_500, 5_000), (9_000, 12_000)], 1.0);
        assert_eq!(map.pieces, [Piece { from: 0, to: 2_000, at: 0 }, Piece { from: 5_000, to: 9_000, at: 2_000 }]);
        assert_eq!(map.length(), 6_000);
        assert_eq!([0, 1_999, 2_000, 5_999].map(|time| map.original(time)), [0, 1_999, 5_000, 8_999]);
        assert_eq!((map.original_end(2_000), map.original_end(0), map.original_end(99_999)), (2_000, 0, 9_000));
        assert_eq!([1_000, 3_000, 5_000, 9_500].map(|time| map.treated(time)), [1_000, 2_000, 2_000, 6_000]);
        for speed in [0.5, 0.8, 1.0, 1.25, 2.0] {
            let map = TimeMap::new(3_600_000, &[(0, 700), (60_000, 61_234), (900_000, 1_800_000)], speed);
            for time in (701..3_600_000).step_by(7_919) {
                if !(60_000..61_234).contains(&time) && !(900_000..1_800_000).contains(&time) {
                    assert!(map.original(map.treated(time)).abs_diff(time) <= 2, "{time} at {speed}");
                }
            }
            assert!((0..map.length()).step_by(997).all(|time| map.original(time) <= map.original(time + 997)));
        }
    }

    #[test]
    fn everything_or_nothing_can_be_removed() {
        let all = TimeMap::new(5_000, &[(0, 5_000)], 1.0);
        assert_eq!((all.length(), all.original(100), all.treated(100)), (0, 0, 0));
        let none = TimeMap::new(5_000, &[], 1.0);
        assert_eq!((none.length(), none.original(5_000), none.treated(1_234)), (5_000, 5_000, 1_234));
        assert_eq!(TimeMap::new(0, &[(1, 2)], 1.0).length(), 0);
    }

    #[test]
    fn a_silence_leaves_some_air_and_a_short_one_stays() {
        let how = Treatment { silence: Some(Silence { over: 1_500, rest: 300 }), ..Treatment::default() };
        let silences = [(1_000, 1_400), (3_000, 6_000)];
        assert_eq!(how.removed(&silences), [(3_150, 5_850)]);
        let more = Treatment { cuts: vec![(5_000, 7_000), (0, 0)], ..how }.tidy();
        assert_eq!(more.removed(&silences), [(3_150, 7_000)]);
        assert!(!more.keeps_time() && !more.is_nothing());
    }

    #[test]
    fn what_comes_from_a_file_is_brought_inside_the_limits() {
        let text = r#"{"noise":200,"gain":1e9,"speed":99,"silence":{"over":1,"rest":9999},"equalizer":[99,-99,0,0,0,0,0],"new":1}"#;
        let one = serde_json::from_str::<Treatment>(text).unwrap().tidy();
        assert_eq!((one.noise, one.gain, one.speed), (Some(100), Some(30.0), Some(2.0)));
        assert_eq!(
            (one.silence, one.equalizer.unwrap()[..2].to_vec()),
            (Some(Silence { over: 200, rest: 100 }), vec![12.0, -12.0])
        );
        assert!(Treatment::default().tidy().is_nothing() && Treatment::default().keeps_time());
        assert_eq!(
            [1, 50, 94, 95].map(|noise| Treatment { noise: Some(noise), ..Treatment::default() }.noise_limit()),
            [Some(4), Some(20), Some(35), Some(0)]
        );
    }
}
