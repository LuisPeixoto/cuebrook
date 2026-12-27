//! The light preview: small pictures of a stretch of a video, made when someone looks at it. It is for the files that the window of the
//! system cannot play, and nothing is kept on disk.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::tools::{Limits, Result, Tools, arguments, input};

/// Pictures in a second of the light preview.
pub const FRAMES: u64 = 12;

impl Tools {
    /// The pictures from a moment on, as JPEG files, one after the other.
    pub fn frames(
        &self,
        source: &Path,
        from: u64,
        seconds: u32,
        height: u32,
        cancel: &AtomicBool,
    ) -> Result<Vec<Vec<u8>>> {
        #[allow(clippy::cast_precision_loss, reason = "a file has few hours")]
        let start = format!("{:.3}", from as f64 / 1_000.0);
        let length = seconds.clamp(1, 20).to_string();
        // Never larger than the video, and with even sides.
        let shape = format!("fps={FRAMES},scale=-2:'min({},ih)'", height.clamp(90, 720) / 2 * 2);
        let list = arguments([
            &"-nostdin",
            &"-v",
            &"error",
            &"-ss",
            &start,
            &"-i",
            &input(source),
            &"-t",
            &length,
            &"-map",
            &"0:V:0",
            &"-an",
            &"-sn",
            &"-vf",
            &shape,
            &"-threads",
            &"2",
            &"-c:v",
            &"mjpeg",
            &"-q:v",
            &"5",
            &"-f",
            &"image2pipe",
            &"pipe:1",
        ]);
        let mut bytes = Vec::new();
        let limits = Limits { time: Duration::from_secs(60), output: 200 << 20 };
        Self::stream(&self.ffmpeg, &list, limits, cancel, |piece| bytes.extend_from_slice(piece))?;
        Ok(pictures(&bytes))
    }
}

/// Parts a row of JPEG files. Inside one, the mark of the end is never followed by the mark of a start.
fn pictures(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut starts: Vec<usize> = bytes
        .windows(4)
        .enumerate()
        .filter(|(at, four)| four[..3] == [0xFF, 0xD8, 0xFF] && (*at == 0 || bytes[..*at].ends_with(&[0xFF, 0xD9])))
        .map(|(at, _)| at)
        .collect();
    starts.push(bytes.len());
    starts.windows(2).map(|pair| bytes[pair[0]..pair[1]].to_vec()).filter(|one| one.ends_with(&[0xFF, 0xD9])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_of_pictures_is_parted_and_a_broken_one_is_left_out() {
        let one = [0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 0xFF, 0xD9];
        let two = [0xFF, 0xD8, 0xFF, 0xDB, 9, 0xFF, 0xD9];
        let all = [&one[..], &two[..], &one[..5]].concat();
        assert_eq!(pictures(&all), [one.to_vec(), two.to_vec()]);
        assert!(pictures(&[]).is_empty());
    }
}
