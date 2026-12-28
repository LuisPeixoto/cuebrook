//! Records what comes from microphones and from the computer. Each source has a file of its own, all of them with the same clock, and what was
//! said is on the disk some moments after: if the app or the computer falls, only the last instant is lost.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream, StreamConfig};

use crate::resample::Resampler;
use crate::source::SoundError;

/// The rate of what is recorded.
pub const RECORDED: u32 = 48_000;
/// The rate that the models of speech read.
const SPEECH: u32 = 16_000;
const BEAT: Duration = Duration::from_millis(100);
/// How far a source can be from the clock before it is brought back, in milliseconds. A computer that plays nothing gives nothing, and the cards
/// of two devices never agree on what a second is.
const LOOSE: u64 = 250;
/// Two sources and one more. Each one is a file that grows.
pub const MOST_SOURCES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum From {
    Microphone,
    /// What the computer plays.
    Computer,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub from: From,
    /// The one that the system uses.
    pub default: bool,
}

/// The sound of the computer, whatever it goes out by.
const COMPUTER: &str = "computer";

/// The devices that can be recorded, without opening any of them.
pub fn devices() -> Vec<Device> {
    if fake().is_some() {
        let one = |id: &str, from| Device { id: id.into(), name: id.into(), from, default: true };
        return vec![one("fake", From::Microphone), one(COMPUTER, From::Computer)];
    }
    let host = cpal::default_host();
    let chosen = host.default_input_device().and_then(|device| device.id().ok());
    let mut found: Vec<Device> = Vec::new();
    for device in host.input_devices().into_iter().flatten() {
        let Ok(id) = device.id() else { continue };
        // On Linux, what a card plays is one more thing to record.
        let monitor = id.id().ends_with(".monitor");
        found.push(Device {
            default: chosen.as_ref() == Some(&id),
            id: id.to_string(),
            name: device.to_string(),
            from: if monitor { From::Computer } else { From::Microphone },
        });
    }
    if computer_can_be_heard() {
        found.push(Device { id: COMPUTER.into(), name: String::new(), from: From::Computer, default: true });
    }
    found
}

/// Windows always lets it, and macOS since 14.2. On Linux each card has its own in the list.
fn computer_can_be_heard() -> bool {
    if cfg!(target_os = "macos") {
        let version = std::process::Command::new("sw_vers").arg("-productVersion").output();
        let version = version.map(|said| String::from_utf8_lossy(&said.stdout).trim().to_owned()).unwrap_or_default();
        let mut parts = version.split('.').map(|part| part.parse::<u32>().unwrap_or(0));
        return (parts.next().unwrap_or(0), parts.next().unwrap_or(0)) >= (14, 2);
    }
    cfg!(windows)
}

static FAKE: OnceLock<PathBuf> = OnceLock::new();

/// From here on, a file takes the place of every device: raw sound, 16 kHz, one channel, 16 bits. It is for the checks, so nobody is ever
/// recorded by one. There is no way back.
pub fn pretend_with(file: PathBuf) {
    let _ = FAKE.set(file);
}

fn fake() -> Option<PathBuf> {
    FAKE.get().cloned()
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Wanted {
    /// The one of a [`Device`]. Empty is the one that the system uses.
    pub id: String,
    pub from: From,
    /// In decibels.
    #[serde(default)]
    pub gain: i32,
}

#[derive(Debug, Clone)]
pub struct Order {
    pub sources: Vec<Wanted>,
    pub stereo: bool,
    /// With decimals, for who works on the sound afterwards. Without it, 16 bits.
    pub fine: bool,
    /// Pauses by itself after this many milliseconds with nobody speaking, and goes on when someone does.
    pub pause_after: Option<u64>,
}

/// How a recording is, ten times in a second.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Beat {
    /// How long the recording is, in milliseconds.
    pub at: u64,
    pub paused: bool,
    /// It paused by itself.
    pub waiting: bool,
    /// The highest sample of each channel of each source, in decibels.
    pub levels: Vec<Vec<f32>>,
    /// The sources that are gone. The others go on, and this one is looked for again.
    pub lost: Vec<usize>,
    /// It could not write. What was written stays, and the recording is over.
    pub failed: bool,
}

/// What a recorded file is.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Track {
    pub file: String,
    pub from: From,
    pub channels: usize,
    pub fine: bool,
}

/// The files that an order makes. They are known before it starts, so who finds them after a fall knows what they are.
pub fn tracks(order: &Order) -> Vec<Track> {
    let one = |(at, source): (usize, &Wanted)| Track {
        file: format!("{at}.raw"),
        from: source.from,
        channels: if order.stereo { 2 } else { 1 },
        fine: order.fine,
    };
    order.sources.iter().take(MOST_SOURCES).enumerate().map(one).collect()
}

/// What a device gives, waiting for who writes.
#[derive(Default)]
struct Inlet {
    samples: Mutex<VecDeque<f32>>,
    gone: AtomicBool,
}

struct Control {
    /// When it was asked to pause and to go on, until who writes sees it. A slow disk makes that much later.
    pauses: Mutex<Vec<(Instant, bool)>>,
    over: AtomicBool,
    gains: Vec<AtomicI32>,
}

/// A recording that goes on until it is stopped or dropped.
pub struct Recorder {
    control: Arc<Control>,
    thread: Option<JoinHandle<u64>>,
}

/// The same sound for the models of speech, with every source together, and how loud each source was in it.
pub struct Speech {
    pub samples: Vec<i16>,
    pub loud: Vec<f32>,
}

impl Recorder {
    /// Starts to record in a folder that exists. `tell` hears how it is, and `speech` gets the sound for the models. Without a folder nothing is
    /// written: it is to see that the sound arrives.
    pub fn start(
        dir: Option<&Path>,
        order: &Order,
        tell: impl Fn(Beat) + Send + 'static,
        speech: Option<Sender<Speech>>,
    ) -> Result<Self, SoundError> {
        if order.sources.is_empty() {
            return Err(SoundError::NoDevice);
        }
        let made = tracks(order);
        let control = Arc::new(Control {
            pauses: Mutex::default(),
            over: AtomicBool::new(false),
            gains: order.sources.iter().map(|source| AtomicI32::new(source.gain)).collect(),
        });
        let (opened, answer) = channel();
        let (dir, order, shared) = (dir.map(Path::to_owned), order.clone(), Arc::clone(&control));
        // The streams of some systems can only live in the thread that opened them.
        let thread = thread::spawn(move || {
            let lines: Result<Vec<_>, _> = made
                .iter()
                .zip(&order.sources)
                .map(|(track, wanted)| Line::open(dir.as_deref(), track, wanted))
                .collect();
            match lines {
                Ok(lines) => {
                    let _ = opened.send(Ok(()));
                    write(lines, &order, &shared, &tell, speech.as_ref())
                }
                Err(error) => {
                    let _ = opened.send(Err(error));
                    0
                }
            }
        });
        match answer.recv() {
            Ok(Ok(())) => Ok(Self { control, thread: Some(thread) }),
            Ok(Err(error)) => Err(error),
            Err(_) => Err(SoundError::NoDevice),
        }
    }

    pub fn pause(&self, paused: bool) {
        self.control.pauses.lock().unwrap_or_else(PoisonError::into_inner).push((Instant::now(), paused));
    }

    /// In decibels, for one source.
    pub fn set_gain(&self, source: usize, gain: i32) {
        if let Some(place) = self.control.gains.get(source) {
            place.store(gain.clamp(-30, 30), Ordering::Relaxed);
        }
    }

    /// Ends it, and says how long it is.
    pub fn stop(mut self) -> u64 {
        self.finish()
    }

    fn finish(&mut self) -> u64 {
        self.control.over.store(true, Ordering::Relaxed);
        self.thread.take().and_then(|thread| thread.join().ok()).unwrap_or(0)
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.finish();
    }
}

/// Something that gives samples while it lives.
enum Tap {
    Card(#[allow(dead_code, reason = "it records while it is not dropped")] Stream),
    Fake(Arc<AtomicBool>),
}

impl Drop for Tap {
    fn drop(&mut self) {
        if let Self::Fake(over) = self {
            over.store(true, Ordering::Relaxed);
        }
    }
}

/// One source on its way to its file.
struct Line {
    wanted: Wanted,
    tap: Option<Tap>,
    inlet: Arc<Inlet>,
    given: usize,
    full: Resampler,
    speech: Resampler,
    file: Option<BufWriter<File>>,
    channels: usize,
    fine: bool,
    /// Frames that are in the file.
    done: u64,
    /// Frames ready to go in.
    ready: Vec<f32>,
    /// What the models of speech did not hear yet, because another source is a little behind.
    unheard: Vec<f32>,
    tried: Instant,
}

impl Line {
    fn open(dir: Option<&Path>, track: &Track, wanted: &Wanted) -> Result<Self, SoundError> {
        let inlet = Arc::new(Inlet::default());
        let (tap, rate, given) = listen(wanted, &inlet)?;
        let file = dir.map(|dir| File::create(dir.join(&track.file))).transpose().map_err(|_| SoundError::Missing)?;
        Ok(Self {
            wanted: wanted.clone(),
            tap: Some(tap),
            inlet,
            given,
            full: Resampler::new(rate, RECORDED, track.channels),
            speech: Resampler::new(RECORDED, SPEECH, 1),
            file: file.map(|file| BufWriter::with_capacity(1 << 18, file)),
            channels: track.channels,
            fine: track.fine,
            done: 0,
            ready: Vec::new(),
            unheard: Vec::new(),
            tried: Instant::now(),
        })
    }

    /// Brings what the device gave, in the channels of the file and at its rate.
    fn bring(&mut self, gain: f32) {
        let given: Vec<f32> = {
            let mut waiting = self.inlet.samples.lock().unwrap_or_else(PoisonError::into_inner);
            let whole = waiting.len() / self.given * self.given;
            waiting.drain(..whole).collect()
        };
        let mut sides = Vec::with_capacity(given.len());
        for frame in given.chunks_exact(self.given) {
            #[allow(clippy::cast_precision_loss, reason = "the channels of a card")]
            let middle = || frame.iter().sum::<f32>() / frame.len() as f32;
            match (self.channels, frame) {
                (1, _) => sides.push(middle() * gain),
                (_, [left, right, ..]) => sides.extend([left * gain, right * gain]),
                (_, one) => sides.extend([one[0] * gain, one[0] * gain]),
            }
        }
        self.full.take(&sides, &mut self.ready);
    }

    /// Looks for a device that left. Until it is back, its place is silence.
    fn seek(&mut self) -> bool {
        if !self.inlet.gone.load(Ordering::Relaxed) {
            return true;
        }
        self.tap = None;
        if self.tried.elapsed() > Duration::from_secs(2) {
            self.tried = Instant::now();
            let inlet = Arc::new(Inlet::default());
            if let Ok((tap, rate, given)) = listen(&self.wanted, &inlet) {
                (self.tap, self.inlet, self.given) = (Some(tap), inlet, given);
                self.full = Resampler::new(rate, RECORDED, self.channels);
                return true;
            }
        }
        false
    }

    /// Brings the source to where the clock is: what is missing is silence, and what is too much leaves.
    fn fit(&mut self, frames: u64) {
        let here = self.done + (self.ready.len() / self.channels) as u64;
        let loose = LOOSE * u64::from(RECORDED) / 1_000;
        if here + loose < frames {
            let missing = usize::try_from(frames - here).unwrap_or(0);
            // What was missing came before what is here.
            let silence = vec![0.0; missing * self.channels];
            self.ready.splice(0..0, silence);
        } else if here > frames + loose {
            let extra = usize::try_from(here - frames).unwrap_or(0).min(self.ready.len() / self.channels);
            self.ready.truncate(self.ready.len() - extra * self.channels);
        }
    }

    /// Leaves only what came in these stretches, that are counted back from now.
    fn keep(&mut self, stretches: &[(Duration, Duration)]) {
        let frames = self.ready.len() / self.channels;
        let place = |back: Duration| {
            let back = back.as_millis() * u128::from(RECORDED) / 1_000;
            frames.saturating_sub(usize::try_from(back).unwrap_or(usize::MAX)) * self.channels
        };
        self.ready = stretches.iter().flat_map(|(from, to)| &self.ready[place(*from)..place(*to)]).copied().collect();
    }

    fn save(&mut self) -> io::Result<()> {
        self.done += (self.ready.len() / self.channels) as u64;
        let Some(file) = &mut self.file else {
            self.ready.clear();
            return Ok(());
        };
        if self.fine {
            for value in &self.ready {
                file.write_all(&value.to_le_bytes())?;
            }
        } else {
            for value in &self.ready {
                file.write_all(&whole(*value).to_le_bytes())?;
            }
        }
        self.ready.clear();
        file.flush()
    }

    /// What was given to the system goes to the disk.
    fn sync(&mut self) -> io::Result<()> {
        let Some(file) = &mut self.file else { return Ok(()) };
        file.flush()?;
        file.get_ref().sync_data()
    }

    fn peaks(&self) -> Vec<f32> {
        let peak = |channel: usize| {
            self.ready.iter().skip(channel).step_by(self.channels).fold(0.0_f32, |top, value| top.max(value.abs()))
        };
        (0..self.channels).map(|channel| (20.0 * peak(channel).max(0.000_01).log10()).max(-100.0)).collect()
    }
}

#[allow(clippy::cast_possible_truncation, reason = "it was brought inside the limits")]
fn whole(value: f32) -> i16 {
    (value.clamp(-1.0, 1.0) * 32_767.0).round() as i16
}

/// Below this, in decibels, nobody speaks.
const QUIET: f32 = -48.0;

/// When it recorded between two moments, counted back from the second, and whether it is paused at the end.
fn running(
    last: Instant,
    now: Instant,
    mut paused: bool,
    changes: Vec<(Instant, bool)>,
) -> (Vec<(Duration, Duration)>, bool) {
    let (mut stretches, mut from) = (Vec::new(), last);
    for (at, asked) in changes {
        let at = at.clamp(last, now);
        if asked && !paused {
            stretches.push((now - from, now - at));
        }
        if !asked && paused {
            from = at;
        }
        paused = asked;
    }
    if !paused {
        stretches.push((now - from, Duration::ZERO));
    }
    (stretches, paused)
}

fn write(
    mut lines: Vec<Line>,
    order: &Order,
    control: &Control,
    tell: &dyn Fn(Beat),
    speech: Option<&Sender<Speech>>,
) -> u64 {
    let mut last = Instant::now();
    // The time that counts: without the pauses.
    let mut time = Duration::ZERO;
    let mut still = Duration::ZERO;
    let mut synced = Instant::now();
    let mut paused = false;
    loop {
        let over = control.over.load(Ordering::Relaxed);
        if !over {
            thread::sleep(BEAT);
        }
        let changes = std::mem::take(&mut *control.pauses.lock().unwrap_or_else(PoisonError::into_inner));
        let now = Instant::now();
        let passed = now - last;
        let whole = !paused && changes.is_empty();
        let stretches;
        (stretches, paused) = running(last, now, paused, changes);
        last = now;
        let mut lost = Vec::new();
        for (at, line) in lines.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss, reason = "from -30 to 30")]
            let gain = 10_f32.powf(control.gains[at].load(Ordering::Relaxed) as f32 / 20.0);
            line.bring(gain);
            if !line.seek() {
                lost.push(at);
            }
        }
        let levels: Vec<_> = lines.iter().map(Line::peaks).collect();
        let loudest = levels.iter().flatten().copied().fold(-100.0, f32::max);
        still = if loudest > QUIET || paused { Duration::ZERO } else { still + passed };
        let waiting = order.pause_after.is_some_and(|most| still.as_millis() >= u128::from(most));
        let writes = !stretches.is_empty() && !waiting;
        let mut failed = false;
        if writes {
            // Late sound is still sound, so a time without pauses is taken as it came.
            if !whole {
                lines.iter_mut().for_each(|line| line.keep(&stretches));
            }
            time += stretches.iter().map(|(from, to)| *from - *to).sum::<Duration>();
            let frames = u64::try_from(time.as_millis()).unwrap_or(u64::MAX) * u64::from(RECORDED) / 1_000;
            lines.iter_mut().for_each(|line| line.fit(frames));
        } else {
            lines.iter_mut().for_each(|line| line.ready.clear());
        }
        if let Some(speech) = speech
            && (writes || over)
        {
            let _ = speech.send(together(&mut lines, over));
        }
        if writes {
            failed = lines.iter_mut().any(|line| line.save().is_err());
            if synced.elapsed() > Duration::from_secs(1) {
                synced = Instant::now();
                failed |= lines.iter_mut().any(|line| line.sync().is_err());
            }
        }
        let at = u64::try_from(time.as_millis()).unwrap_or(u64::MAX);
        tell(Beat { at, paused: paused || waiting, waiting, levels, lost, failed });
        if over || failed {
            for line in &mut lines {
                let _ = line.sync();
            }
            return at;
        }
    }
}

/// Every source in one sound for the models of speech. The cards do not give at the same moment, so only what all of them already gave goes, and
/// the rest waits for the next time: a tenth of a second is never counted twice. At the end, what is missing of one is silence.
fn together(lines: &mut [Line], over: bool) -> Speech {
    for line in lines.iter_mut() {
        #[allow(clippy::cast_precision_loss, reason = "one or two channels")]
        let mono: Vec<_> = line
            .ready
            .chunks_exact(line.channels)
            .map(|frame| frame.iter().sum::<f32>() / frame.len() as f32)
            .collect();
        line.speech.take(&mono, &mut line.unheard);
    }
    let lengths = lines.iter().map(|line| line.unheard.len());
    let length = if over { lengths.max() } else { lengths.min() }.unwrap_or(0);
    let samples = (0..length).map(|at| whole(lines.iter().filter_map(|line| line.unheard.get(at)).sum())).collect();
    let loud = lines
        .iter_mut()
        .map(|line| {
            let mine = line.unheard.drain(..length.min(line.unheard.len()));
            #[allow(clippy::cast_precision_loss, reason = "a tenth of a second")]
            let power = mine.map(|value| value * value).sum::<f32>() / length.max(1) as f32;
            power
        })
        .collect();
    Speech { samples, loud }
}

fn listen(wanted: &Wanted, inlet: &Arc<Inlet>) -> Result<(Tap, u32, usize), SoundError> {
    if let Some(file) = fake() {
        return pretend(&file, wanted.from, inlet);
    }
    let host = cpal::default_host();
    let device = if wanted.id.is_empty() {
        host.default_input_device()
    } else if wanted.id == COMPUTER {
        // Recording a device of output is hearing what goes to it.
        host.default_output_device()
    } else {
        wanted.id.parse().ok().and_then(|id| host.device_by_id(&id))
    };
    let device = device.ok_or(SoundError::NoDevice)?;
    let config = if wanted.id == COMPUTER { device.default_output_config() } else { device.default_input_config() };
    let config = config.map_err(|error| refused(&error))?;
    let format = config.sample_format();
    let config: StreamConfig = config.into();
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, config, inlet),
        SampleFormat::I16 => build::<i16>(&device, config, inlet),
        SampleFormat::I24 => build::<cpal::I24>(&device, config, inlet),
        SampleFormat::I32 => build::<i32>(&device, config, inlet),
        SampleFormat::U16 => build::<u16>(&device, config, inlet),
        SampleFormat::U8 => build::<u8>(&device, config, inlet),
        _ => return Err(SoundError::NoDevice),
    }
    .map_err(|error| refused(&error))?;
    stream.play().map_err(|error| refused(&error))?;
    Ok((Tap::Card(stream), config.sample_rate, usize::from(config.channels).max(1)))
}

fn refused(error: &cpal::Error) -> SoundError {
    if error.kind() == cpal::ErrorKind::PermissionDenied { SoundError::NotAllowed } else { SoundError::NoDevice }
}

fn build<T: SizedSample>(device: &cpal::Device, config: StreamConfig, inlet: &Arc<Inlet>) -> Result<Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let (to, gone) = (Arc::clone(inlet), Arc::clone(inlet));
    // If nobody comes for it, what is old leaves: ten seconds of the fastest card.
    const MOST: usize = 10 * 192_000 * 2;
    device.build_input_stream(
        config,
        move |samples: &[T], _| {
            let mut waiting = to.samples.lock().unwrap_or_else(PoisonError::into_inner);
            waiting.extend(samples.iter().map(|value| value.to_sample::<f32>()));
            let extra = waiting.len().saturating_sub(MOST);
            waiting.drain(..extra);
        },
        move |error| {
            use cpal::ErrorKind::{DeviceChanged, RealtimeDenied, Xrun};
            if !matches!(error.kind(), DeviceChanged | RealtimeDenied | Xrun) {
                gone.gone.store(true, Ordering::Relaxed);
            }
        },
        None,
    )
}

/// Gives a file as a device would, a little at a time. The computer gives the same one, much lower.
fn pretend(file: &Path, from: From, inlet: &Arc<Inlet>) -> Result<(Tap, u32, usize), SoundError> {
    let bytes = std::fs::read(file).map_err(|_| SoundError::Missing)?;
    let volume = if from == From::Computer { 0.1 } else { 1.0 };
    let samples: Vec<f32> =
        bytes.as_chunks::<2>().0.iter().map(|pair| f32::from(i16::from_le_bytes(*pair)) / 32_768.0 * volume).collect();
    let (over, inlet) = (Arc::new(AtomicBool::new(false)), Arc::clone(inlet));
    let stop = Arc::clone(&over);
    thread::spawn(move || {
        let start = Instant::now();
        let mut given = 0;
        while !stop.load(Ordering::Relaxed) {
            let due = usize::try_from(start.elapsed().as_millis()).unwrap_or(0) * SPEECH as usize / 1_000;
            let piece = (given..due).map(|at| samples.get(at).copied().unwrap_or(0.0));
            inlet.samples.lock().unwrap_or_else(PoisonError::into_inner).extend(piece);
            given = due;
            thread::sleep(Duration::from_millis(20));
        }
    });
    Ok((Tap::Fake(over), SPEECH, 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples(path: &Path) -> Vec<i16> {
        std::fs::read(path).unwrap().as_chunks::<2>().0.iter().map(|pair| i16::from_le_bytes(*pair)).collect()
    }

    fn line(channels: usize, dir: &Path) -> Line {
        Line {
            wanted: Wanted { id: String::new(), from: From::Microphone, gain: 0 },
            tap: None,
            inlet: Arc::default(),
            given: 1,
            full: Resampler::new(RECORDED, RECORDED, channels),
            speech: Resampler::new(RECORDED, SPEECH, 1),
            file: Some(BufWriter::new(File::create(dir.join("line")).unwrap())),
            channels,
            fine: false,
            done: 0,
            ready: Vec::new(),
            unheard: Vec::new(),
            tried: Instant::now(),
        }
    }

    #[test]
    fn a_source_that_stops_or_runs_is_brought_back_to_the_clock() {
        let dir = tempfile::tempdir().unwrap();
        let mut line = line(2, dir.path());
        line.ready = vec![0.5; 2 * 4_800];
        // A little late is only the way of the cards.
        line.fit(9_600);
        assert_eq!(line.ready.len(), 2 * 4_800);
        line.fit(48_000);
        assert_eq!((line.ready.len(), line.ready[0], line.ready[2 * 48_000 - 1]), (2 * 48_000, 0.0, 0.5));
        line.save().unwrap();
        line.ready = vec![0.5; 2 * 48_000];
        line.fit(60_000);
        assert_eq!(line.ready.len(), 2 * 12_000);
        line.save().unwrap();
        assert_eq!((line.done, samples(&dir.path().join("line")).len()), (60_000, 120_000));
    }

    #[test]
    fn a_pause_is_where_it_was_asked_for() {
        let now = Instant::now();
        let ms = Duration::from_millis;
        let back = |millis| now - ms(millis);
        let last = back(400);
        let stretch = |from, to| (ms(from), ms(to));
        for (was, changes, stretches, is) in [
            (false, vec![], vec![stretch(400, 0)], false),
            (true, vec![], vec![], true),
            (false, vec![(back(100), true)], vec![stretch(400, 100)], true),
            (true, vec![(back(100), false)], vec![stretch(100, 0)], false),
            (false, vec![(back(300), true), (back(100), false)], vec![stretch(400, 300), stretch(100, 0)], false),
            (true, vec![(back(300), false), (back(100), true)], vec![stretch(300, 100)], true),
            // Asked twice, and asked before it began.
            (false, vec![(back(300), true), (back(200), true)], vec![stretch(400, 300)], true),
            (true, vec![(back(300), false), (back(200), false)], vec![stretch(300, 0)], false),
            (true, vec![(back(900), false)], vec![stretch(400, 0)], false),
        ] {
            assert_eq!(running(last, now, was, changes.clone()), (stretches, is), "{was} {changes:?}");
        }
        let dir = tempfile::tempdir().unwrap();
        let mut line = line(2, dir.path());
        line.ready = (0..2 * 19_200_u16).map(|at| f32::from(at / 2)).collect();
        line.keep(&[stretch(400, 300), stretch(100, 0)]);
        assert_eq!(line.ready.len(), 2 * 9_600);
        assert_eq!(
            (line.ready[0], line.ready[9_599], line.ready[9_600], line.ready[19_199]),
            (0.0, 4_799.0, 14_400.0, 19_199.0)
        );
        line.keep(&[]);
        assert!(line.ready.is_empty());
    }

    #[test]
    fn sources_that_come_one_after_the_other_are_still_heard_together() {
        let dir = tempfile::tempdir().unwrap();
        let mut lines = [line(1, dir.path()), line(1, dir.path())];
        let mut heard = Vec::new();
        // A tenth of a second of one, and then of the other, for two seconds: it is what two cards do, and it is one second of sound.
        for at in 0..20 {
            lines[at % 2].ready = vec![if at % 2 == 0 { 0.5 } else { 0.25 }; 4_800];
            heard.extend(together(&mut lines, at == 19).samples);
            lines.iter_mut().for_each(|line| line.ready.clear());
        }
        assert!(heard.len().abs_diff(16_000) < 100, "{}", heard.len());
        assert!(heard[100..15_000].iter().all(|value| value.abs_diff(24_575) < 700), "both are in all of it");
    }

    /// In one test, because the file that takes the place of the devices is chosen for the whole process.
    #[test]
    fn what_was_said_is_on_the_disk_while_it_is_recorded() {
        let dir = tempfile::tempdir().unwrap();
        let voice: Vec<u8> = (0..16_000 * 20_u32)
            .flat_map(|at| i16::try_from(at % 200 * 100).unwrap().wrapping_sub(10_000).to_le_bytes())
            .collect();
        let file = dir.path().join("voice.raw");
        std::fs::write(&file, voice).unwrap();
        pretend_with(file);
        let found = devices();
        assert_eq!(found.len(), 2);
        let order = Order {
            sources: found.iter().map(|one| Wanted { id: one.id.clone(), from: one.from, gain: 0 }).collect(),
            stereo: false,
            fine: false,
            pause_after: None,
        };
        let made = tracks(&order);
        let beats = Arc::new(Mutex::new(Vec::new()));
        let (kept, (speech, heard)) = (Arc::clone(&beats), channel());
        let recorder =
            Recorder::start(Some(dir.path()), &order, move |beat| kept.lock().unwrap().push(beat), Some(speech))
                .unwrap();
        thread::sleep(Duration::from_millis(1_500));
        // Whoever reads the file now finds everything but the last instant, as after a fall.
        let there = samples(&dir.path().join(&made[0].file)).len();
        assert!((48_000..80_000).contains(&there), "{there}");
        recorder.pause(true);
        thread::sleep(Duration::from_millis(500));
        recorder.pause(false);
        recorder.set_gain(0, -6);
        thread::sleep(Duration::from_millis(500));
        let length = recorder.stop();
        assert!((1_900..2_500).contains(&length), "the pause does not count: {length}");
        let [one, other] = [0, 1].map(|at| samples(&dir.path().join(&made[at].file)));
        for track in [&one, &other] {
            assert!((track.len() as u64 / 48).abs_diff(length) <= LOOSE + 100, "{} and {length}", track.len() / 48);
        }
        let top = |list: &[i16]| list.iter().map(|value| i32::from(value.unsigned_abs())).max().unwrap();
        assert!(top(&one) > 9_000 && top(&other) < 1_500, "each one is alone in its file");
        // Six decibels are half.
        let (before, after) = (top(&one[..48_000]), top(&one[one.len() - 9_600..]));
        assert!((40..60).contains(&(after * 100 / before)), "{before} and {after}");
        let beats = beats.lock().unwrap();
        assert!(beats.iter().any(|beat| beat.paused) && beats.iter().all(|beat| !beat.failed && beat.lost.is_empty()));
        // Of the whole recording: in one beat alone, a busy computer can bring nothing.
        let [voice, computer] =
            [0, 1].map(|source| beats.iter().map(|beat| beat.levels[source][0]).fold(-100.0, f32::max));
        assert!(voice > computer + 15.0 && computer > -100.0, "{voice} and {computer}");
        let all: usize = heard.iter().map(|piece: Speech| piece.samples.len()).sum();
        assert!((all as u64 / 16).abs_diff(length) < 300, "{all}");

        // A disk that takes long: the pause is where the person asked for it, and nothing that was said before it is lost.
        let slow =
            Recorder::start(Some(dir.path()), &order, |_| thread::sleep(Duration::from_millis(350)), None).unwrap();
        let start = Instant::now();
        let mut ran = Duration::ZERO;
        for (runs, pauses) in [(900, 450), (650, 200)] {
            let from = Instant::now();
            thread::sleep(Duration::from_millis(runs));
            slow.pause(true);
            ran += from.elapsed();
            thread::sleep(Duration::from_millis(pauses));
            slow.pause(false);
        }
        let from = Instant::now();
        thread::sleep(Duration::from_millis(100));
        let asked = ran + from.elapsed();
        let length = Duration::from_millis(slow.stop());
        let most = ran + from.elapsed();
        assert!(
            length + Duration::from_millis(40) >= asked && length <= most + Duration::from_millis(40),
            "{length:?} is not between {asked:?} and {most:?}, in {:?}",
            start.elapsed()
        );
    }
}
