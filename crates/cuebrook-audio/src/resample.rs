//! Changes how many samples a sound has in a second. What would not fit in the new rate is taken out first, so nothing false is heard.

use std::f64::consts::PI;

/// How many samples of each side a new one is made of, at the lower of the two rates.
const REACH: usize = 16;
/// Places between two samples where the filter is known.
const FINE: usize = 256;

/// It keeps what it needs between one piece and the next, so a sound can come in pieces of any size.
pub struct Resampler {
    channels: usize,
    step: f64,
    /// How far each side goes, in samples of the source.
    side: usize,
    table: Vec<f32>,
    kept: Vec<f32>,
    /// The place of the next sample, in samples of the source from the start of what is kept.
    at: f64,
    same: bool,
}

impl Resampler {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "rates of sound cards"
    )]
    pub fn new(from: u32, to: u32, channels: usize) -> Self {
        let channels = channels.max(1);
        // A little below the limit, so the filter has room to fall.
        let cut = (f64::from(to) / f64::from(from)).min(1.0) * 0.94;
        let side = (REACH as f64 / cut).ceil() as usize;
        let table = (0..=side * FINE)
            .map(|place| {
                let x = place as f64 / FINE as f64;
                let wave = if place == 0 { 1.0 } else { (PI * x * cut).sin() / (PI * x * cut) };
                let window = 0.5 + 0.5 * (PI * x / side as f64).cos();
                (wave * window * cut) as f32
            })
            .collect();
        let same = from == to;
        // Silence before the start, so the first sample has both sides.
        let kept = if same { Vec::new() } else { vec![0.0; side * channels] };
        Self { channels, step: f64::from(from) / f64::from(to), side, table, kept, at: side as f64, same }
    }

    /// Takes a piece, with the channels one after the other, and adds to `out` what can already be made.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "places inside a short piece"
    )]
    pub fn take(&mut self, piece: &[f32], out: &mut Vec<f32>) {
        if self.same {
            out.extend_from_slice(piece);
            return;
        }
        self.kept.extend_from_slice(piece);
        let frames = self.kept.len() / self.channels;
        while self.at + self.side as f64 + 1.0 < frames as f64 {
            let middle = self.at.floor() as usize;
            let first = middle + 1 - self.side;
            for channel in 0..self.channels {
                let mut sum = 0.0;
                for place in first..=middle + self.side {
                    let far = ((place as f64 - self.at).abs() * FINE as f64).round() as usize;
                    sum += self.kept[place * self.channels + channel] * self.table.get(far).copied().unwrap_or(0.0);
                }
                out.push(sum);
            }
            self.at += self.step;
        }
        let done = (self.at.floor() as usize).saturating_sub(self.side);
        if done > 4_096 {
            self.kept.drain(..done * self.channels);
            self.at -= done as f64;
        }
    }
}

#[cfg(test)]
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, reason = "short sounds that are made here")]
mod tests {
    use std::f64::consts::TAU;

    use super::*;

    fn tone(rate: u32, hertz: f64, seconds: f64) -> Vec<f32> {
        #[allow(clippy::cast_sign_loss, reason = "a length")]
        let count = (f64::from(rate) * seconds) as usize;
        (0..count).map(|at| ((TAU * hertz * at as f64 / f64::from(rate)).sin() * 0.5) as f32).collect()
    }

    fn change(sound: &[f32], from: u32, to: u32, channels: usize, piece: usize) -> Vec<f32> {
        let (mut work, mut out) = (Resampler::new(from, to, channels), Vec::new());
        sound.chunks(piece * channels).for_each(|part| work.take(part, &mut out));
        out
    }

    #[test]
    fn a_tone_is_the_same_tone_at_another_rate() {
        for (from, to) in [(44_100, 48_000), (48_000, 16_000), (16_000, 48_000), (96_000, 48_000), (48_000, 48_000)] {
            let made = change(&tone(from, 440.0, 1.0), from, to, 1, 441);
            let right = tone(to, 440.0, 1.0);
            assert!(right.len().abs_diff(made.len()) < 200, "{from} to {to}: {}", made.len());
            let wrong = made.iter().zip(&right).skip(400).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            assert!(wrong < 0.01, "{from} to {to}: {wrong}");
        }
    }

    #[test]
    fn what_does_not_fit_is_silent_and_pieces_change_nothing() {
        // 11 kHz does not exist at 16 kHz. Without the filter it would be heard as 5 kHz.
        let made = change(&tone(48_000, 11_000.0, 0.5), 48_000, 16_000, 1, 480);
        assert!(made[200..].iter().all(|value| value.abs() < 0.01));
        let two: Vec<_> = tone(44_100, 300.0, 0.3).iter().flat_map(|value| [*value, 0.0]).collect();
        let whole = change(&two, 44_100, 48_000, 2, 1 << 20);
        for piece in [1, 7, 1_000] {
            assert_eq!(change(&two, 44_100, 48_000, 2, piece), whole, "{piece}");
        }
        assert!(whole.as_chunks::<2>().0.iter().all(|pair| pair[1].abs() < 0.000_1), "a side never leaks to the other");
    }
}
