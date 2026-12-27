//! With a FLAC made by the FFmpeg of the app, as the light copies are.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use cuebrook_audio::{Player, Source};
use tempfile::TempDir;

/// Each second has one value, so a sample says where it is.
fn sound(seconds: i16) -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let flac = dir.path().join("a.flac");
    let body: Vec<u8> = (0..seconds).flat_map(|n| [(n * 100).to_le_bytes(); 16_000].concat()).collect();
    let binaries = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/src-tauri/binaries");
    let name = format!("cuebrook-ffmpeg-{}-", std::env::consts::ARCH);
    let program = std::fs::read_dir(binaries)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.file_name().unwrap().to_string_lossy().starts_with(&name))
        .expect("run tools/build-ffmpeg.sh before the tests");
    let end = ["-c:a", "flac", "-frame_size", "4096"];
    let mut wav = Vec::new();
    let size = u32::try_from(body.len()).unwrap();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + size).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x80\x3e\0\0\0\x7d\0\0\x02\0\x10\0data");
    wav.extend_from_slice(&size.to_le_bytes());
    wav.extend_from_slice(&body);
    let file = dir.path().join("a.wav");
    std::fs::write(&file, wav).unwrap();
    let done = Command::new(program).args(["-v", "error", "-i"]).arg(&file).args(end).arg(&flac).status().unwrap();
    assert!(done.success());
    (dir, flac)
}

#[test]
fn a_moment_is_found_to_the_sample() {
    let (_dir, flac) = sound(30);
    let mut source = Source::open(&flac).unwrap();
    for (at, before, after) in [(0, 0, 100), (12_000, 1_200, 1_300), (7_500, 700, 800), (29_999, 2_900, 0)] {
        source.seek(at);
        let mut samples = Vec::new();
        while samples.len() < 16_001 {
            let Some(block) = source.block() else { break };
            samples.extend(block);
        }
        #[allow(clippy::cast_possible_truncation, reason = "a small number")]
        let value = |at: usize| samples.get(at).map(|sample| (sample * 32_768.0).round() as i32);
        assert_eq!(value(0), Some(before), "{at}");
        let next = usize::try_from(1_000 - at % 1_000).unwrap() * 16;
        assert_eq!(value(next - 1), Some(before), "{at}");
        assert_eq!(value(next).unwrap_or(0), after, "{at}");
    }
    source.seek(99_000);
    assert!(source.block().is_none());
    assert!(Source::open(Path::new("/nowhere.flac")).is_err());
}

/// Silent, because the volume is zero. A server has no card, so it is not run there.
#[test]
#[ignore = "needs a sound card"]
fn it_plays_from_a_click_in_a_tenth_of_a_second_and_stops_where_it_was_asked() {
    let (_dir, flac) = sound(30);
    let (tell, told) = channel();
    let player = Player::open(&flac, 0.0, move |spot| {
        let _ = tell.send((Instant::now(), spot));
    })
    .unwrap();
    let start = Instant::now();
    player.play(10_000, Some(11_000), 1.0);
    let mut first = None;
    let last = loop {
        let (at, spot) = told.recv_timeout(Duration::from_secs(5)).unwrap();
        if spot.at > 10_000 {
            first.get_or_insert(at - start);
        }
        if !spot.playing {
            break spot;
        }
    };
    let took = start.elapsed();
    println!("first sound after {first:?}, whole in {took:?}");
    assert_eq!(last.at, 11_000);
    assert!(
        first.unwrap() < Duration::from_millis(250) && (900..1_500).contains(&took.as_millis()),
        "{first:?} {took:?}"
    );
    // The card is open now, so a click is heard at once.
    let again = Instant::now();
    player.play(20_000, None, 2.0);
    let (at, _) = told.iter().find(|(_, spot)| spot.at > 20_000).unwrap();
    println!("second click after {:?}", at - again);
    assert!(at - again < Duration::from_millis(100), "{:?}", at - again);
    std::thread::sleep(Duration::from_millis(600));
    player.pause();
    let paused = told.iter().find(|(_, spot)| !spot.playing).unwrap().1;
    assert!((20_600..21_600).contains(&paused.at), "{paused:?}");
}
