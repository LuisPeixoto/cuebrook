//! The real program, with real voices. The second person is the first one with another pitch, so no recording of anyone else is needed.
//! They need the program built, and the model of voices in `CUEBROOK_TEST_VOICES`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use cuebrook_voice::{People, Said, Search, VoiceError, Voices, alike};

const RATE: usize = 16_000;

fn here(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)
}

fn voices() -> Voices {
    let binaries = here("apps/desktop/src-tauri/binaries");
    let start = format!("cuebrook-voice-{}-", std::env::consts::ARCH);
    let program = fs::read_dir(&binaries)
        .unwrap()
        .flatten()
        .find(|entry| entry.file_name().to_string_lossy().starts_with(&start));
    Voices {
        program: program.expect("tools/build-voice.sh was not run").path(),
        segments: binaries.join("voice-segments.onnx"),
        clean: binaries.join("voice-clean.onnx"),
        sounds: binaries.join("voice-sounds.onnx"),
        labels: binaries.join("voice-sounds.csv"),
    }
}

fn address() -> Vec<i16> {
    let bytes = fs::read(here("crates/cuebrook-engine/tests/fixtures/address.raw")).unwrap();
    bytes.as_chunks::<2>().0.iter().map(|pair| i16::from_le_bytes(*pair)).collect()
}

/// The same words, higher and faster: for who listens, someone else.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "short sound")]
fn someone_else(sound: &[i16]) -> Vec<i16> {
    (0..)
        .map(|at| at as f64 * 1.35)
        .take_while(|at| (*at as usize) + 1 < sound.len())
        .map(|at| {
            let (left, part) = (at as usize, at.fract());
            (f64::from(sound[left]) * (1.0 - part) + f64::from(sound[left + 1]) * part) as i16
        })
        .collect()
}

/// Puts each piece in its second. Gives back the sound and who speaks when.
fn talk(pieces: &[(usize, usize, &[i16])]) -> (Vec<u8>, Vec<Said>) {
    let end = pieces.iter().map(|(at, _, sound)| at * RATE + sound.len()).max().unwrap();
    let mut mixed = vec![0_i16; end];
    let mut said = Vec::new();
    for (at, who, sound) in pieces {
        for (place, value) in mixed[at * RATE..].iter_mut().zip(*sound) {
            *place = place.saturating_add(value / 2);
        }
        let from = *at as u64 * 1_000;
        said.push(Said { from, to: from + (sound.len() / 16) as u64, who: *who });
    }
    (mixed.iter().flat_map(|value| value.to_le_bytes()).collect(), said)
}

fn find(sound: &[u8], people: Option<usize>, signatures: bool) -> People {
    let dir = tempfile::tempdir().unwrap();
    let audio = dir.path().join("fala de duas pessoas.raw");
    fs::write(&audio, sound).unwrap();
    let model = PathBuf::from(std::env::var_os("CUEBROOK_TEST_VOICES").expect("the path of the model of voices"));
    let search = Search { audio: &audio, voices: &model, people, signatures, threads: 4 };
    voices().people(&search, &AtomicBool::new(false), &mut |_| {}).unwrap()
}

/// In milliseconds: when this person speaks in both lists.
fn both(a: &[Said], who: usize, b: &[Said], other: usize) -> u64 {
    let mine = a.iter().filter(|one| one.who == who);
    mine.flat_map(|one| {
        b.iter().filter(|two| two.who == other).map(|two| one.to.min(two.to).saturating_sub(one.from.max(two.from)))
    })
    .sum()
}

#[test]
#[ignore = "needs the model of voices"]
fn two_people_are_told_apart_also_when_they_speak_at_once() {
    let (ana, rui) = (address(), someone_else(&address()));
    let (sound, said) = talk(&[(0, 0, &ana), (12, 1, &rui), (22, 0, &ana), (29, 1, &rui)]);
    for people in [None, Some(2)] {
        let found = find(&sound, people, true);
        assert_eq!(found.count(), 2, "{people:?}: {:?}", found.turns);
        for who in 0..2 {
            let all: u64 = said.iter().filter(|one| one.who == who).map(|one| one.to - one.from).sum();
            let right = both(&said, who, &found.turns, who);
            let wrong = both(&said, who, &found.turns, 1 - who);
            println!("{people:?}, person {who}: {right} ms of {all} right, {wrong} ms with the other");
            // The recording has pauses, and they are not speech.
            assert!(right * 10 >= all * 6, "{right} of {all}");
        }
        // From second 29 to 33 they speak together. A pause of one of them is not together.
        let at_once: u64 = found
            .turns
            .iter()
            .filter(|one| one.who == 0)
            .flat_map(|one| {
                found
                    .turns
                    .iter()
                    .filter(|two| two.who == 1)
                    .map(|two| one.to.min(two.to).saturating_sub(one.from.max(two.from)))
            })
            .sum();
        println!("{at_once} ms together");
        assert!((800..6_000).contains(&at_once), "{at_once}");
        let signatures: Vec<_> = found.signatures.iter().map(|one| one.clone().unwrap()).collect();
        assert!(alike(&signatures[0], &signatures[1]) < cuebrook_voice::SAME);
    }
}

#[test]
#[ignore = "needs the model of voices"]
fn silence_has_nobody_and_stopping_is_at_once() {
    assert_eq!(find(&vec![0; RATE * 2 * 12], None, true), People::default());
    let dir = tempfile::tempdir().unwrap();
    let audio = dir.path().join("long.raw");
    let bytes: Vec<u8> = address().iter().flat_map(|value| value.to_le_bytes()).collect();
    fs::write(&audio, bytes.repeat(60)).unwrap();
    let (cancel, start) = (AtomicBool::new(false), Instant::now());
    let answer = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(1_500));
            cancel.store(true, Ordering::Relaxed);
        });
        voices().listen(&audio, 4, &cancel, &mut |_| {})
    });
    assert_eq!(answer, Err(VoiceError::Cancelled));
    assert!(start.elapsed() < Duration::from_secs(4), "{:?}", start.elapsed());
}
