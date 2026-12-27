//! What a sound is made of: how loud it is, where it is silent, and whether it hums. It is measured while it is read, so a day of it takes
//! the memory of a minute.

use std::f64::consts::{FRAC_1_SQRT_2, TAU};
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Everything here works at this rate. It is the one of video, and the one of the filter that measures volume.
pub const FULL: u32 = 48_000;
/// The volume is looked at in stretches of this many milliseconds.
pub const STEP: u64 = 20;
const FRAME: usize = FULL as usize / 1_000 * STEP as usize;
/// Below this there is nothing: it is the noise of the numbers.
const FLOOR: f32 = -100.0;
/// Shorter than this is only the space between two words.
const SHORTEST: u64 = 300;

/// A filter of the second order.
#[derive(Clone, Copy, Default)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    past: [f64; 2],
}

impl Biquad {
    fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.past[0];
        self.past[0] = self.b[1] * x - self.a[0] * y + self.past[1];
        self.past[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// How the ear weighs a sound, as ITU-R BS.1770 writes it for 48 kHz.
fn ear() -> [Biquad; 2] {
    [
        Biquad {
            b: [1.535_124_859_586_97, -2.691_696_189_406_38, 1.198_392_810_852_85],
            a: [-1.690_659_293_182_41, 0.732_480_774_215_85],
            past: [0.0; 2],
        },
        Biquad { b: [1.0, -2.0, 1.0], a: [-1.990_047_454_833_98, 0.990_072_250_366_21], past: [0.0; 2] },
    ]
}

/// What was measured of a sound.
#[derive(Debug, Clone, PartialEq)]
pub struct Measured {
    /// In milliseconds.
    pub length: u64,
    /// The highest sample, in decibels.
    pub peak: f32,
    /// The volume of the whole, in LUFS. None when there is only silence.
    pub loudness: Option<f32>,
    /// The volume of each [`STEP`], in decibels.
    pub levels: Vec<f32>,
    /// The hum of the electric network, 50 or 60 Hz, when it is there.
    pub hum: Option<u32>,
}

/// Hears a sound piece by piece: 48 kHz, 32-bit floats, with the channels one after the other.
pub struct Meter {
    channels: usize,
    rest: Vec<u8>,
    ears: Vec<[Biquad; 2]>,
    /// The power of each tenth of a second, weighted. Four of them are a block.
    tenths: Vec<f64>,
    tenth: (f64, usize),
    frame: (f64, usize),
    levels: Vec<f32>,
    peak: f32,
    samples: u64,
    hum: Hum,
}

const TENTH: usize = FULL as usize / 10;

impl Meter {
    pub fn new(channels: usize) -> Self {
        Self {
            channels: channels.max(1),
            rest: Vec::new(),
            ears: vec![ear(); channels.max(1)],
            tenths: Vec::new(),
            tenth: (0.0, 0),
            frame: (0.0, 0),
            levels: Vec::new(),
            peak: 0.0,
            samples: 0,
            hum: Hum::default(),
        }
    }

    pub fn take(&mut self, bytes: &[u8]) {
        self.rest.extend_from_slice(bytes);
        let size = self.channels * 4;
        let whole = self.rest.len() / size * size;
        let rest = self.rest.split_off(whole);
        let ready = std::mem::replace(&mut self.rest, rest);
        for sample in ready.chunks_exact(size) {
            let (mut heard, mut plain, mut middle) = (0.0, 0.0, 0.0);
            for (value, ears) in sample.as_chunks::<4>().0.iter().zip(&mut self.ears) {
                let value = f32::from_le_bytes(*value);
                let value = if value.is_finite() { value } else { 0.0 };
                self.peak = self.peak.max(value.abs());
                let value = f64::from(value);
                let [first, second] = ears;
                let weighed = second.run(first.run(value));
                heard += weighed * weighed;
                plain += value * value;
                middle += value;
            }
            #[allow(clippy::cast_precision_loss, reason = "one or two channels")]
            let count = self.channels as f64;
            self.hum.take(middle / count);
            self.samples += 1;
            self.tenth = (self.tenth.0 + heard, self.tenth.1 + 1);
            if self.tenth.1 == TENTH {
                #[allow(clippy::cast_precision_loss, reason = "a tenth of a second")]
                self.tenths.push(self.tenth.0 / TENTH as f64);
                self.tenth = (0.0, 0);
            }
            self.frame = (self.frame.0 + plain / count, self.frame.1 + 1);
            if self.frame.1 == FRAME {
                self.close_frame();
            }
        }
    }

    fn close_frame(&mut self) {
        #[allow(clippy::cast_precision_loss, reason = "a part of a second")]
        self.levels.push(decibels(self.frame.0 / self.frame.1 as f64));
        self.frame = (0.0, 0);
    }

    pub fn finish(mut self) -> Measured {
        if self.frame.1 > 0 {
            self.close_frame();
        }
        Measured {
            length: self.samples * 1_000 / u64::from(FULL),
            peak: decibels(f64::from(self.peak) * f64::from(self.peak)),
            loudness: loudness(&self.tenths),
            levels: self.levels,
            hum: self.hum.finish(),
        }
    }
}

#[allow(clippy::cast_possible_truncation, reason = "a volume in decibels")]
fn decibels(power: f64) -> f32 {
    if power > 0.0 { ((10.0 * power.log10()) as f32).max(FLOOR) } else { FLOOR }
}

/// The volume of the whole: what is silent does not count, and what is much lower than the rest does not either.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, reason = "a volume in decibels")]
fn loudness(tenths: &[f64]) -> Option<f32> {
    let blocks: Vec<f64> = tenths.windows(4).map(|four| four.iter().sum::<f64>() / 4.0).collect();
    let volume = |power: f64| -0.691 + 10.0 * power.log10();
    let mean = |list: &[f64]| (!list.is_empty()).then(|| list.iter().sum::<f64>() / list.len() as f64);
    let loud: Vec<_> = blocks.into_iter().filter(|power| *power > 0.0 && volume(*power) > -70.0).collect();
    let gate = volume(mean(&loud)?) - 10.0;
    let kept: Vec<_> = loud.into_iter().filter(|power| volume(*power) > gate).collect();
    mean(&kept).map(|power| volume(power) as f32)
}

/// Listens to one second at a time for the two frequencies of the electric networks and for the first echo of each one.
struct Hum {
    /// The frequencies, each one with its place, and what is around it.
    tones: Vec<(f64, [f64; 2])>,
    /// What is being put together before it is listened to.
    sum: (f64, usize),
    count: usize,
    seconds: Vec<[f64; 2]>,
}

/// The frequencies are so low that one value for each of these is enough.
const GROUP: usize = 24;
const LOW: usize = FULL as usize / GROUP;

/// What turns a tone into its next value.
#[allow(clippy::cast_precision_loss, reason = "two thousand")]
fn turn(tone: f64) -> f64 {
    2.0 * (TAU * tone / LOW as f64).cos()
}

/// What is measured around each frequency, to know whether it stands out.
const AROUND: [f64; 4] = [-9.0, -5.0, 5.0, 9.0];
const NETWORKS: [f64; 2] = [50.0, 60.0];

impl Default for Hum {
    fn default() -> Self {
        let near = |tone: f64| std::iter::once(tone).chain(AROUND.map(|far| tone + far));
        let tones = NETWORKS.iter().flat_map(|base| near(*base).chain(near(base * 2.0))).map(|tone| (tone, [0.0; 2]));
        Self { tones: tones.collect(), sum: (0.0, 0), count: 0, seconds: Vec::new() }
    }
}

impl Hum {
    fn take(&mut self, value: f64) {
        self.sum = (self.sum.0 + value, self.sum.1 + 1);
        if self.sum.1 < GROUP {
            return;
        }
        let value = std::mem::take(&mut self.sum).0;
        for (tone, past) in &mut self.tones {
            let now = value + turn(*tone) * past[0] - past[1];
            *past = [now, past[0]];
        }
        self.count += 1;
        if self.count == LOW {
            self.count = 0;
            let mut powers = self.tones.iter_mut().map(|(tone, past)| {
                let [one, two] = std::mem::take(past);
                (one * one + two * two - turn(*tone) * one * two).max(1e-12)
            });
            let mut stands = || {
                let tone = powers.next().unwrap_or(0.0);
                let around: f64 = powers.by_ref().take(AROUND.len()).sum::<f64>() / 4.0;
                tone / around
            };
            // The loudest of the frequency and of its first echo.
            let second = [stands().max(stands()), stands().max(stands())];
            self.seconds.push(second);
        }
    }

    /// It hums when it stands out in many of the seconds. It hides under a voice and is there again in each pause, and a voice passes by
    /// these frequencies and does not stay.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "50 or 60")]
    fn finish(self) -> Option<u32> {
        if self.seconds.len() < 3 {
            return None;
        }
        let share =
            |at: usize| self.seconds.iter().filter(|second| second[at] > 30.0).count() * 10 / self.seconds.len();
        let (one, other) = (share(0), share(1));
        let best = usize::from(other > one);
        (one.max(other) >= 4).then_some(NETWORKS[best] as u32)
    }
}

/// Where nobody speaks and nothing happens, in milliseconds. What is silent in a quiet room is not the same as in a street, so the line is
/// drawn between the lowest and the loudest of each recording.
pub fn silences(levels: &[f32]) -> Vec<(u64, u64)> {
    let mut sorted = levels.to_vec();
    sorted.sort_by(f32::total_cmp);
    let Some(last) = sorted.len().checked_sub(1) else { return Vec::new() };
    let (quiet, loud) = (sorted[last / 10], sorted[last * 19 / 20]);
    // Everything has the same volume: there is no silence, or there is nothing else.
    if loud < -65.0 {
        return vec![(0, levels.len() as u64 * STEP)];
    }
    if loud - quiet < 9.0 {
        return Vec::new();
    }
    let line = (quiet + 6.0).max(loud - 34.0).min(loud - 9.0);
    let mut out = Vec::new();
    let mut start = None;
    for at in 0..=levels.len() {
        // One step alone above the line is a click, and not speech.
        let silent = levels.get(at).is_some_and(|level| {
            *level < line || (at > 0 && levels[at - 1] < line && levels.get(at + 1).is_some_and(|next| *next < line))
        });
        match (silent, start) {
            (true, None) => start = Some(at as u64 * STEP),
            (false, Some(from)) => {
                let to = at as u64 * STEP;
                if to - from >= SHORTEST {
                    out.push((from, to));
                }
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// Copies a raw sound without the stretches that were removed. Where two pieces meet, one ends and the other begins in a hundredth of a
/// second, without a click. The places are exact, to one sample.
pub fn cut(source: &Path, out: &Path, channels: usize, keep: &[(u64, u64)]) -> io::Result<()> {
    const FADE: u64 = FULL as u64 / 200;
    let mut from = BufReader::with_capacity(1 << 20, File::open(source)?);
    let mut to = BufWriter::with_capacity(1 << 20, File::create(out)?);
    let size = channels.max(1) as u64 * 4;
    let end = from.get_ref().metadata()?.len() / size;
    let mut frame = vec![0; usize::try_from(size).unwrap_or(8)];
    for (start, finish) in keep {
        let place = |time: u64| (time * u64::from(FULL) / 1_000).min(end);
        let (start, finish) = (place(*start), place(*finish));
        from.seek(SeekFrom::Start(start * size))?;
        for at in start..finish {
            from.read_exact(&mut frame)?;
            // The start and the end of the whole sound stay as they are.
            let inside = if start == 0 { FADE } else { at - start };
            let left = if finish == end { FADE } else { finish - 1 - at };
            let near = inside.min(left);
            if near < FADE {
                #[allow(clippy::cast_precision_loss, reason = "some hundreds")]
                let volume = near as f32 / FADE as f32;
                for value in frame.as_chunks_mut::<4>().0 {
                    *value = (f32::from_le_bytes(*value) * volume).to_le_bytes();
                }
            }
            to.write_all(&frame)?;
        }
    }
    to.into_inner().map_err(io::IntoInnerError::into_error)?.sync_all()
}

/// What goes in a dubbed sound. Every file is raw, at [`FULL`], with 32-bit floats: two channels, and one for the dubbing.
pub struct Blend<'a> {
    /// The voice of the original, or the whole original when nothing was separated.
    pub original: &'a Path,
    /// Music and everything else.
    pub rest: Option<&'a Path>,
    pub dub: &'a Path,
    /// In decibels.
    pub original_gain: f32,
    pub rest_gain: f32,
    pub dub_gain: f32,
    /// The music goes down while the dubbing speaks.
    pub duck: bool,
    /// Where the dubbing speaks, in milliseconds and in order.
    pub said: &'a [(u64, u64)],
    /// Where the original voice stays as it was, because nobody took its place.
    pub kept: &'a [(u64, u64)],
}

/// How long a volume takes to change, in samples: a fifth of a second.
const SLOPE: f32 = FULL as f32 / 5.0;
/// How much the music goes down.
const DUCKED: f32 = -9.0;

/// Whether each moment is inside of a stretch, with a slope at each side. It is asked in order, so it never looks back.
struct Gate<'a> {
    spans: &'a [(u64, u64)],
    at: usize,
    level: f32,
}

impl Gate<'_> {
    fn next(&mut self, sample: u64) -> f32 {
        let time = sample * 1_000 / u64::from(FULL);
        while self.spans.get(self.at).is_some_and(|(_, to)| *to <= time) {
            self.at += 1;
        }
        // It begins a little before, so the change is done when the first word comes.
        let inside = self.spans.get(self.at).is_some_and(|(from, _)| *from <= time + 200);
        let step = 1.0 / SLOPE;
        self.level = (self.level + if inside { step } else { -step }).clamp(0.0, 1.0);
        self.level
    }
}

/// Puts the dubbing over the original. It is as long as the original, whatever the dubbing has.
pub fn blend(how: &Blend<'_>, out: &Path) -> io::Result<()> {
    let open = |path: &Path| File::open(path).map(|file| BufReader::with_capacity(1 << 20, file));
    let (mut original, mut dub) = (open(how.original)?, open(how.dub)?);
    let mut rest = how.rest.map(open).transpose()?;
    let mut to = BufWriter::with_capacity(1 << 20, File::create(out)?);
    let gain = |decibels: f32| 10_f32.powf(decibels / 20.0);
    let (low, full, over) = (gain(how.original_gain), 1.0_f32, gain(how.dub_gain));
    let (music, ducked) = (gain(how.rest_gain), gain(how.rest_gain + DUCKED));
    let mut speaks = Gate { spans: how.said, at: 0, level: 0.0 };
    let mut keeps = Gate { spans: how.kept, at: 0, level: 0.0 };
    let mut sample = 0;
    while let Some(voice) = frame::<2>(&mut original)? {
        let music_now = match &mut rest {
            Some(rest) => frame::<2>(rest)?.unwrap_or_default(),
            None => [0.0; 2],
        };
        let said = frame::<1>(&mut dub)?.unwrap_or_default()[0] * over;
        let (speaking, keeping) = (speaks.next(sample), keeps.next(sample));
        let voice_gain = low + (full.max(low) - low) * keeping;
        let music_gain = if how.duck { music + (ducked - music) * speaking } else { music };
        for side in 0..2 {
            to.write_all(&(voice[side] * voice_gain + music_now[side] * music_gain + said).to_le_bytes())?;
        }
        sample += 1;
    }
    to.into_inner().map_err(io::IntoInnerError::into_error)?.sync_all()
}

/// One moment of a raw sound. None is the end.
fn frame<const SIDES: usize>(from: &mut impl Read) -> io::Result<Option<[f32; SIDES]>> {
    let mut out = [0.0; SIDES];
    for (at, value) in out.iter_mut().enumerate() {
        let mut bytes = [0; 4];
        match from.read_exact(&mut bytes) {
            Ok(()) => *value = f32::from_le_bytes(bytes),
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof && at == 0 => return Ok(None),
            Err(error) => return Err(error),
        }
    }
    Ok(Some(out))
}

/// The filters of the equaliser, for the bands that are not at zero.
pub(crate) fn equalizer(bands: &[f32; 7]) -> Vec<String> {
    let all = cuebrook_core::treat::BANDS.iter().zip(bands);
    let used = all.filter(|(_, gain)| gain.abs() >= 0.1);
    used.map(|(tone, gain)| format!("equalizer=f={tone}:t=q:w={FRAC_1_SQRT_2:.3}:g={gain:.1}")).collect()
}

#[cfg(test)]
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, reason = "short sounds that are made here")]
mod tests {
    use super::*;

    fn tone(hertz: f64, volume: f64, seconds: f64) -> Vec<f32> {
        (0..(f64::from(FULL) * seconds) as usize)
            .map(|at| ((TAU * hertz * at as f64 / f64::from(FULL)).sin() * volume) as f32)
            .collect()
    }

    fn bytes(sound: &[f32]) -> Vec<u8> {
        sound.iter().flat_map(|value| value.to_le_bytes()).collect()
    }

    fn measure(sound: &[f32], channels: usize, piece: usize) -> Measured {
        let mut meter = Meter::new(channels);
        bytes(sound).chunks(piece).for_each(|part| meter.take(part));
        meter.finish()
    }

    #[test]
    fn the_volume_is_the_one_of_the_norm() {
        // The norm gives this example: a tone of 997 Hz at full volume in one channel is -3.01 LUFS.
        let one = measure(&tone(997.0, 1.0, 3.0), 1, 4_001);
        assert!((one.loudness.unwrap() + 3.01).abs() < 0.05, "{:?}", one.loudness);
        assert!(one.peak.abs() < 0.01 && one.length == 3_000 && one.levels.len() == 150);
        let low = measure(&tone(997.0, 0.1, 3.0), 1, 999);
        assert!((low.loudness.unwrap() + 23.01).abs() < 0.05);
        // The same in two channels is three decibels more.
        let both: Vec<_> = tone(997.0, 0.1, 3.0).iter().flat_map(|value| [*value, *value]).collect();
        assert!((measure(&both, 2, 77).loudness.unwrap() + 20.0).abs() < 0.05);
        // Silence around it does not make it lower.
        let mut long = vec![0.0; FULL as usize * 4];
        long.extend(tone(997.0, 0.1, 3.0));
        assert!((measure(&long, 1, 4_096).loudness.unwrap() + 23.01).abs() < 0.5);
        let nothing = measure(&vec![0.0; 48_000], 1, 512);
        assert_eq!((nothing.loudness, nothing.peak), (None, FLOOR));
        assert_eq!(measure(&[f32::NAN; 9_600], 1, 512).loudness, None);
    }

    #[test]
    fn a_hum_is_found_under_a_voice_and_a_voice_is_not_one() {
        let voice = |at: usize| {
            let time = at as f64 / f64::from(FULL);
            // It goes up and down, as a voice does, passes by 100 and 120 Hz, and stops to breathe.
            let speaks = if time % 3.0 < 1.6 { 0.3 } else { 0.0 };
            (TAU * (130.0 * time + 6.0 * (TAU * 0.7 * time).sin())).sin() * speaks
        };
        for (hum, volume, expected) in
            [(60.0, 0.02, Some(60)), (50.0, 0.02, Some(50)), (100.0, 0.02, Some(50)), (60.0, 0.0, None)]
        {
            let sound: Vec<_> =
                tone(hum, volume, 9.0).iter().enumerate().map(|(at, value)| value + voice(at) as f32).collect();
            assert_eq!(measure(&sound, 1, 4_096).hum, expected, "{hum} Hz at {volume}");
        }
    }

    #[test]
    fn silence_is_found_in_a_quiet_room_and_in_a_street() {
        for noise in [0.000_1, 0.02] {
            let mut sound = tone(300.0, 0.3, 2.0);
            sound.extend(tone(200.0, noise, 1.5));
            sound.extend(tone(300.0, 0.3, 1.0));
            sound.extend(tone(200.0, noise, 0.2));
            sound.extend(tone(300.0, 0.3, 1.0));
            let found = silences(&measure(&sound, 1, 4_096).levels);
            assert_eq!(found.len(), 1, "{noise}: {found:?}");
            assert!(found[0].0.abs_diff(2_000) <= 20 && found[0].1.abs_diff(3_500) <= 20, "{found:?}");
        }
        assert!(silences(&measure(&tone(300.0, 0.3, 2.0), 1, 4_096).levels).is_empty());
        assert_eq!(silences(&[FLOOR; 100]), [(0, 2_000)]);
        assert!(silences(&[]).is_empty());
    }

    #[test]
    fn the_dubbing_goes_over_and_the_rest_makes_room() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        let flat = |value: f32, count: usize| bytes(&vec![value; count]);
        let second = FULL as usize;
        std::fs::write(path("voice"), flat(0.1, second * 2 * 6)).unwrap();
        std::fs::write(path("rest"), flat(0.2, second * 2 * 6)).unwrap();
        // It ends before the original, and nothing breaks.
        let mut dub = vec![0.0; second * 2];
        dub.extend(vec![0.4; second]);
        std::fs::write(path("dub"), bytes(&dub)).unwrap();
        let (original, rest, dub) = (path("voice"), path("rest"), path("dub"));
        let how = Blend {
            original: &original,
            rest: Some(&rest),
            dub: &dub,
            original_gain: -20.0,
            rest_gain: 0.0,
            dub_gain: 0.0,
            duck: true,
            said: &[(2_000, 3_000)],
            kept: &[(4_500, 5_500)],
        };
        blend(&how, &path("out")).unwrap();
        let made = std::fs::read(path("out")).unwrap();
        assert_eq!(made.len(), second * 2 * 6 * 4, "it is as long as the original");
        let at = |time: f64| f32::from_le_bytes(made[(time * 48_000.0) as usize * 8..][..4].try_into().unwrap());
        let near =
            |time: f64, value: f32| assert!((at(time) - value).abs() < 0.003, "{time}: {} and not {value}", at(time));
        near(1.0, 0.01 + 0.2);
        near(2.5, 0.01 + 0.2 * 0.3548 + 0.4);
        near(3.8, 0.21);
        near(5.0, 0.1 + 0.2);
        near(5.9, 0.21);
        blend(&Blend { rest: None, duck: false, ..how }, &path("out")).unwrap();
        assert_eq!(std::fs::metadata(path("out")).unwrap().len(), made.len() as u64);
    }

    #[test]
    fn a_cut_is_exact_and_has_no_click() {
        let dir = tempfile::tempdir().unwrap();
        let (source, out) = (dir.path().join("in"), dir.path().join("out"));
        // Two channels: one says the time, and the other never changes.
        let sound: Vec<f32> = (0..FULL).flat_map(|at| [at as f32, 1.0]).collect();
        std::fs::write(&source, bytes(&sound)).unwrap();
        cut(&source, &out, 2, &[(0, 100), (250, 400), (900, 5_000)]).unwrap();
        let made = std::fs::read(&out).unwrap();
        let made: Vec<_> = made.as_chunks::<4>().0.iter().map(|value| f32::from_le_bytes(*value)).collect();
        assert_eq!(made.len(), 2 * 48 * (100 + 150 + 100));
        let time = |at: usize| made[at * 2];
        assert_eq!((time(0), time(1_000), time(48 * 150)), (0.0, 1_000.0, 48.0 * 300.0));
        assert_eq!(made[made.len() - 2], 47_999.0);
        let steps = made.as_chunks::<2>().0.iter().map(|pair| pair[1]).collect::<Vec<_>>();
        assert!(steps.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 0.01), "it goes down and up slowly");
        assert_eq!((steps[48 * 100 - 1], steps[48 * 100]), (0.0, 0.0));
    }
}
