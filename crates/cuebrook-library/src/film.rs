use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use cuebrook_core::{Format, MediaId};
use cuebrook_media::FRAMES;

use crate::{Library, Problem, Result, lock};

/// Seconds of the light preview that are made at once, and how many of them stay in memory.
const STRETCH: u64 = 4;
const KEPT: usize = 6;

type Pictures = Arc<Vec<Vec<u8>>>;
/// A place for each stretch, so two pictures of the same one wait for the same work.
type Place = Arc<Mutex<Option<Pictures>>>;

/// The last stretches of the light preview.
#[derive(Default)]
pub(crate) struct Reel(Mutex<Vec<((MediaId, u64), Place)>>);

impl Library {
    /// The video of a file, to be played by the window, and the name of its format on the web.
    pub fn film(&self, media: MediaId) -> Result<(PathBuf, &'static str)> {
        let media = self.store().one_media(media)?.media;
        if media.probe.video.is_none() {
            return Err(Problem::NotFound);
        }
        let kind = match media.format {
            Format::Webm => "video/webm",
            Format::Mkv => "video/x-matroska",
            Format::Avi => "video/x-msvideo",
            Format::Mov => "video/quicktime",
            _ => "video/mp4",
        };
        Ok((PathBuf::from(media.path), kind))
    }

    /// The picture of the light preview at a moment.
    pub fn frame(&self, media: MediaId, at: u64) -> Result<Vec<u8>> {
        let stretch = at / 1_000 / STRETCH;
        let place = {
            let mut reel = lock(&self.reel.0);
            let found = reel.iter().position(|(key, _)| *key == (media, stretch)).map(|at| reel.remove(at));
            let one = found.unwrap_or_else(|| ((media, stretch), Place::default()));
            let place = Arc::clone(&one.1);
            reel.push(one);
            if reel.len() > KEPT {
                reel.remove(0);
            }
            place
        };
        let mut place = lock(&place);
        if place.is_none() {
            let (path, _) = self.film(media)?;
            let tools = self.tools.as_ref().ok_or(Problem::ToolsMissing)?;
            let never = AtomicBool::new(false);
            let from = stretch * STRETCH * 1_000;
            let seconds = u32::try_from(STRETCH).unwrap_or(4);
            *place = Some(Arc::new(tools.frames(&path, from, seconds, 480, &never)?));
        }
        let pictures = place.as_ref().ok_or(Problem::NotFound)?;
        let index = usize::try_from((at - stretch * STRETCH * 1_000) * FRAMES / 1_000).unwrap_or(0);
        pictures.get(index).or(pictures.last()).cloned().ok_or(Problem::NotFound)
    }
}
