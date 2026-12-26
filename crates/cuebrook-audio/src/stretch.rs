/// Thirty milliseconds: longer than the slowest voice needs, and short enough for no echo.
const FRAME: usize = 480;
const STEP: usize = FRAME / 2;
/// How far to look for the place where two pieces meet without a click.
const LOOK: usize = 128;

/// Makes a speech faster or slower and keeps the voice as it is. Pieces are laid over each other where they are most alike (WSOLA).
pub struct Stretch {
    speed: f32,
    input: Vec<f32>,
    /// Where the next piece starts in the input, before the search. It has a fraction, so the speed is exact in a long sound.
    place: f32,
    /// The second half of the last piece, that fades out under the next one.
    tail: Vec<f32>,
}

impl Stretch {
    pub fn new(speed: f32) -> Self {
        Self { speed: speed.clamp(0.25, 4.0), input: Vec::new(), place: 0.0, tail: Vec::new() }
    }

    /// Takes a block and gives back what is ready. At the normal speed nothing is touched.
    pub fn take(&mut self, block: &[f32]) -> Vec<f32> {
        if (self.speed - 1.0).abs() < 0.001 {
            return block.to_vec();
        }
        self.input.extend_from_slice(block);
        let mut out = Vec::new();
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "small and positive"
        )]
        while self.place as usize + LOOK + FRAME <= self.input.len() {
            let from = self.place as usize;
            let best = if self.tail.is_empty() { from } else { self.alike(from) };
            let piece = &self.input[best..best + FRAME];
            if self.tail.is_empty() {
                out.extend_from_slice(&piece[..STEP]);
            } else {
                out.extend((0..STEP).map(|at| {
                    let share = at as f32 / STEP as f32;
                    self.tail[at] * (1.0 - share) + piece[at] * share
                }));
            }
            self.tail = piece[STEP..].to_vec();
            self.place += STEP as f32 * self.speed;
        }
        // What will not be read again leaves.
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "small and positive"
        )]
        {
            let done = (self.place as usize).min(self.input.len());
            self.input.drain(..done);
            self.place -= done as f32;
        }
        out
    }

    fn alike(&self, from: usize) -> usize {
        let score = |start: usize| -> f32 {
            // One in two is enough to choose, and takes half of the time.
            let pairs = self.tail.iter().zip(&self.input[start..start + STEP]).step_by(2);
            let (mut both, mut energy) = (0.0, 1e-6);
            for (a, b) in pairs {
                both += a * b;
                energy += b * b;
            }
            both / f32::sqrt(energy)
        };
        (from..from + LOOK).step_by(2).max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap_or(from)
    }
}

#[cfg(test)]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a short sound"
)]
mod tests {
    use super::*;

    fn tone(seconds: usize) -> Vec<f32> {
        (0..seconds * 16_000).map(|at| (at as f32 * 200.0 * std::f32::consts::TAU / 16_000.0).sin() * 0.5).collect()
    }

    /// How many times the sound goes up through zero in a second: its note.
    fn note(sound: &[f32]) -> f32 {
        let ups = sound.windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count();
        ups as f32 * 16_000.0 / sound.len() as f32
    }

    #[test]
    fn the_time_changes_and_the_note_does_not() {
        for speed in [0.5, 0.75, 1.0, 1.25, 1.5, 2.0] {
            let mut stretch = Stretch::new(speed);
            let out: Vec<f32> = tone(4).chunks(1_000).flat_map(|block| stretch.take(block)).collect();
            let wanted = 4.0 / speed;
            assert!((out.len() as f32 / 16_000.0 - wanted).abs() < 0.1, "{speed}: {}", out.len());
            assert!((note(&out) - 200.0).abs() < 4.0, "{speed}: {}", note(&out));
            let jump = out.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);
            assert!(jump < 0.08, "{speed} clicks: {jump}");
        }
    }
}
