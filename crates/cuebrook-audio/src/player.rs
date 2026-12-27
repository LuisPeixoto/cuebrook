use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream, StreamConfig};

use crate::source::{RATE, SoundError, Source};
use crate::stretch::Stretch;

/// Where the sound is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    pub at: u64,
    pub playing: bool,
    /// It was asked to play, and no sound card answered.
    pub silent: bool,
}

enum Order {
    Play { from: u64, until: Option<u64>, speed: f32 },
    Pause,
    End,
}

/// Samples ready to be heard. A fifth of a second: enough for a slow moment of the computer, and little to throw away after a click.
const AHEAD: usize = RATE as usize / 5;
const BEAT: Duration = Duration::from_millis(15);
/// Opening the card takes a fifth of a second. It stays open for a while after a sound, so the next click is heard at once.
const IDLE: Duration = Duration::from_secs(30);

/// What the callback of the sound card reads. It never waits long: the other side holds it only to add a block.
#[derive(Default)]
struct Belt {
    samples: Mutex<VecDeque<f32>>,
    /// Samples that were heard since the last order.
    heard: AtomicU64,
}

/// Plays one sound at a time. The card of the system is only taken while something plays.
pub struct Player {
    orders: Sender<Order>,
    thread: Option<JoinHandle<()>>,
}

impl Player {
    /// `tell` hears where the sound is, some times in a second while it plays, and once when it stops.
    pub fn open(path: &Path, volume: f32, tell: impl Fn(Spot) + Send + 'static) -> Result<Self, SoundError> {
        // Only to know now whether it can be read.
        drop(Source::open(path)?);
        let (orders, asked) = channel();
        let path = path.to_owned();
        let thread = thread::spawn(move || work(&path, volume, &asked, &tell));
        Ok(Self { orders, thread: Some(thread) })
    }

    /// Plays from a moment, until another one or the end.
    pub fn play(&self, from: u64, until: Option<u64>, speed: f32) {
        let _ = self.orders.send(Order::Play { from, until, speed });
    }

    pub fn pause(&self) {
        let _ = self.orders.send(Order::Pause);
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.orders.send(Order::End);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// What is playing now.
struct Turn {
    source: Source,
    stretch: Stretch,
    from: u64,
    until: u64,
    speed: f32,
    /// Everything was read. What is left is on the belt.
    over: bool,
}

fn work(path: &Path, volume: f32, asked: &Receiver<Order>, tell: &dyn Fn(Spot)) {
    let belt = Arc::new(Belt::default());
    let mut turn: Option<Turn> = None;
    let mut stream: Option<Way> = None;
    let mut last = 0;
    loop {
        let order = if turn.is_some() {
            asked.recv_timeout(BEAT)
        } else if stream.is_some() {
            asked.recv_timeout(IDLE)
        } else {
            asked.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match order {
            Ok(Order::End) | Err(RecvTimeoutError::Disconnected) => return,
            Ok(Order::Pause) => {
                if let Some(turn) = turn.take() {
                    last = place(&turn, &belt);
                    belt.samples.lock().unwrap_or_else(PoisonError::into_inner).clear();
                }
                tell(Spot { at: last, playing: false, silent: false });
            }
            Ok(Order::Play { from, until, speed }) => {
                turn = None;
                belt.samples.lock().unwrap_or_else(PoisonError::into_inner).clear();
                belt.heard.store(0, Ordering::Relaxed);
                let started = Source::open(path).and_then(|mut source| {
                    source.seek(from);
                    if stream.is_none() {
                        stream = Some(way(&belt, volume)?);
                    }
                    let until = until.unwrap_or(u64::MAX);
                    Ok(Turn { source, stretch: Stretch::new(speed), from, until, speed, over: false })
                });
                match started {
                    Ok(new) => turn = Some(new),
                    Err(error) => {
                        tell(Spot { at: from, playing: false, silent: error == SoundError::NoDevice });
                    }
                }
                last = from;
            }
            Err(RecvTimeoutError::Timeout) if turn.is_none() => stream = None,
            Err(RecvTimeoutError::Timeout) => {}
        }
        let Some(now) = &mut turn else { continue };
        fill(now, &belt);
        let at = place(now, &belt);
        let empty = belt.samples.lock().unwrap_or_else(PoisonError::into_inner).is_empty();
        if at >= now.until || (now.over && empty) {
            last = at.min(now.until);
            turn = None;
            belt.samples.lock().unwrap_or_else(PoisonError::into_inner).clear();
            tell(Spot { at: last, playing: false, silent: false });
        } else {
            last = at;
            tell(Spot { at, playing: true, silent: false });
        }
    }
}

fn place(turn: &Turn, belt: &Belt) -> u64 {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "hours fit"
    )]
    let gone = (belt.heard.load(Ordering::Relaxed) as f64 * 1_000.0 / f64::from(RATE) * f64::from(turn.speed)) as u64;
    turn.from + gone
}

fn fill(turn: &mut Turn, belt: &Belt) {
    while !turn.over {
        if belt.samples.lock().unwrap_or_else(PoisonError::into_inner).len() >= AHEAD {
            return;
        }
        match turn.source.block() {
            Some(block) => {
                let ready = turn.stretch.take(&block);
                belt.samples.lock().unwrap_or_else(PoisonError::into_inner).extend(ready);
            }
            None => turn.over = true,
        }
    }
}

static PRETEND: AtomicBool = AtomicBool::new(false);

/// From here on, a computer without a sound card has one that nobody hears, with the same clock. It is for the checks, that also run in servers.
pub fn pretend_without_a_card() {
    PRETEND.store(true, Ordering::Relaxed);
}

/// Something that takes samples from the belt while it lives.
enum Way {
    Card(#[allow(dead_code, reason = "it plays while it is not dropped")] Stream),
    Nobody(Arc<AtomicBool>),
}

impl Drop for Way {
    fn drop(&mut self) {
        if let Self::Nobody(over) = self {
            over.store(true, Ordering::Relaxed);
        }
    }
}

fn way(belt: &Arc<Belt>, volume: f32) -> Result<Way, SoundError> {
    match listen(belt, volume) {
        Err(SoundError::NoDevice) if PRETEND.load(Ordering::Relaxed) => Ok(nobody(belt)),
        card => card.map(Way::Card),
    }
}

/// Takes the samples at the pace of a card.
fn nobody(belt: &Arc<Belt>) -> Way {
    let over = Arc::new(AtomicBool::new(false));
    let (stop, belt) = (Arc::clone(&over), Arc::clone(belt));
    thread::spawn(move || {
        let (start, mut gone) = (Instant::now(), 0);
        while !stop.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(10));
            let due = usize::try_from(start.elapsed().as_millis()).unwrap_or(0) * RATE as usize / 1_000;
            let mut samples = belt.samples.lock().unwrap_or_else(PoisonError::into_inner);
            let count = (due - gone).min(samples.len());
            samples.drain(..count);
            belt.heard.fetch_add(count as u64, Ordering::Relaxed);
            gone = due;
        }
    });
    Way::Nobody(over)
}

/// Opens the card and starts to hear the belt.
fn listen(belt: &Arc<Belt>, volume: f32) -> Result<Stream, SoundError> {
    let device = cpal::default_host().default_output_device().ok_or(SoundError::NoDevice)?;
    let config = device.default_output_config().map_err(|_| SoundError::NoDevice)?;
    let format = config.sample_format();
    let config: StreamConfig = config.into();
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, config, belt, volume),
        SampleFormat::I16 => build::<i16>(&device, config, belt, volume),
        SampleFormat::I32 => build::<i32>(&device, config, belt, volume),
        SampleFormat::U16 => build::<u16>(&device, config, belt, volume),
        SampleFormat::U8 => build::<u8>(&device, config, belt, volume),
        _ => return Err(SoundError::NoDevice),
    }
    .map_err(|_| SoundError::NoDevice)?;
    stream.play().map_err(|_| SoundError::NoDevice)?;
    Ok(stream)
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: StreamConfig,
    belt: &Arc<Belt>,
    volume: f32,
) -> Result<Stream, cpal::Error> {
    let belt = Arc::clone(belt);
    let channels = usize::from(config.channels);
    let mut rate = Rate::new(config.sample_rate);
    device.build_output_stream(
        config,
        move |out: &mut [T], _| {
            let mut samples = belt.samples.lock().unwrap_or_else(PoisonError::into_inner);
            let mut heard = 0;
            for frame in out.chunks_mut(channels) {
                let value = rate.next(|| {
                    let sample = samples.pop_front();
                    heard += u64::from(sample.is_some());
                    sample.unwrap_or(0.0)
                });
                frame.fill(T::from_sample((value * volume).clamp(-1.0, 1.0)));
            }
            belt.heard.fetch_add(heard, Ordering::Relaxed);
        },
        // The card left. The sound stops moving, and the next order looks for another one.
        |_| {},
        None,
    )
}

/// From the samples of the light copy to the ones of the card, with a curve through the four that are near.
struct Rate {
    step: f32,
    place: f32,
    near: [f32; 4],
}

impl Rate {
    fn new(to: u32) -> Self {
        #[allow(clippy::cast_precision_loss, reason = "a rate is small")]
        Self { step: RATE as f32 / to as f32, place: 0.0, near: [0.0; 4] }
    }

    fn next(&mut self, mut pull: impl FnMut() -> f32) -> f32 {
        while self.place >= 1.0 {
            self.near = [self.near[1], self.near[2], self.near[3], pull()];
            self.place -= 1.0;
        }
        let ([a, b, c, d], t) = (self.near, self.place);
        self.place += self.step;
        b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
    }
}

#[cfg(test)]
#[allow(clippy::cast_precision_loss, reason = "short sounds")]
mod tests {
    use super::*;

    #[test]
    fn a_card_that_nobody_hears_keeps_the_time() {
        let belt = Arc::new(Belt::default());
        belt.samples.lock().unwrap().extend(vec![0.5; RATE as usize]);
        let way = nobody(&belt);
        thread::sleep(Duration::from_millis(400));
        let heard = || belt.heard.load(Ordering::Relaxed) * 1_000 / u64::from(RATE);
        let first = heard();
        assert!((300..900).contains(&first), "{first}");
        drop(way);
        thread::sleep(Duration::from_millis(50));
        let last = heard();
        thread::sleep(Duration::from_millis(50));
        assert_eq!(heard(), last, "it stops when it is let go");
    }

    #[test]
    fn another_rate_is_the_same_sound() {
        for to in [16_000, 44_100, 48_000] {
            let mut rate = Rate::new(to);
            let mut at = 0_u32;
            let wave = |time: f32| (time * 300.0 * std::f32::consts::TAU).sin();
            let out: Vec<f32> = (0..to)
                .map(|_| {
                    rate.next(|| {
                        at += 1;
                        wave((at - 1) as f32 / RATE as f32)
                    })
                })
                .collect();
            assert!((at as f32 - RATE as f32).abs() < 4.0, "{to}: {at}");
            // The curve is two samples late.
            let worst = (1_000..to as usize)
                .map(|n| (out[n] - wave(n as f32 / to as f32 - 3.0 / RATE as f32)).abs())
                .fold(0.0, f32::max);
            assert!(worst < 0.03, "{to}: {worst}");
        }
    }
}
