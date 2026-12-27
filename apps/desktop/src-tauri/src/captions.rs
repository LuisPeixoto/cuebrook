//! The commands of the subtitles, and the address where the window finds the video and its light preview.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use cuebrook_api::Films;
use cuebrook_core::{LayerId, MediaId, SegmentId};
use cuebrook_library::{CaptionState, CaptionView, Library, Problem, Solution, StyleView};
use cuebrook_subtitles::{Fault, Rules, Style};
use serde::Serialize;
use tauri::http::{Request, Response, StatusCode, header};
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Manager, Runtime};

use crate::commands::{Desk, Shelf};

type Result<T> = std::result::Result<T, Problem>;

#[tauri::command(async)]
pub fn make_captions(shelf: Desk, text: LayerId, style: Option<Style>) -> Result<LayerId> {
    shelf.get()?.make_captions(text, style.as_ref())
}

#[tauri::command(async)]
pub fn caption_states(shelf: Desk, media: MediaId) -> Result<Vec<CaptionState>> {
    shelf.get()?.caption_states(media)
}

#[tauri::command(async)]
pub fn read_captions(shelf: Desk, id: LayerId) -> Result<CaptionView> {
    shelf.get()?.caption_view(id)
}

#[tauri::command(async)]
pub fn follow_text(shelf: Desk, id: LayerId, force: bool) -> Result<usize> {
    shelf.get()?.follow_text(id, force)
}

#[tauri::command(async)]
pub fn keep_captions(shelf: Desk, id: LayerId) -> Result<()> {
    shelf.get()?.keep_captions(id)
}

#[tauri::command(async)]
pub fn set_rules(shelf: Desk, id: LayerId, rules: Rules, again: bool) -> Result<()> {
    shelf.get()?.set_rules(id, &rules, again)
}

#[tauri::command(async)]
pub fn fix_captions(shelf: Desk, id: LayerId, only: Vec<(SegmentId, Fault)>) -> Result<usize> {
    shelf.get()?.fix_captions(id, &only)
}

#[tauri::command(async)]
pub fn read_solution(shelf: Desk, id: LayerId, cue: SegmentId, fault: Fault) -> Result<Option<Solution>> {
    shelf.get()?.solution(id, cue, fault)
}

#[tauri::command(async)]
pub fn accept_caption(shelf: Desk, id: LayerId, cue: SegmentId, fault: Fault) -> Result<()> {
    shelf.get()?.accept_caption(id, cue, fault)
}

#[tauri::command(async)]
pub fn set_style(shelf: Desk, id: LayerId, style: Style, every: bool) -> Result<()> {
    shelf.get()?.set_style(id, &style, every)
}

#[derive(Serialize)]
pub struct Styles {
    /// The ones that come with the app. The interface has their names, in each language.
    ready: Vec<StyleView>,
    own: Vec<StyleView>,
}

#[tauri::command(async)]
pub fn read_styles(shelf: Desk) -> Result<Styles> {
    let ready = Style::ready().map(|(id, style)| StyleView { id: id.into(), name: String::new(), style });
    Ok(Styles { ready: ready.into(), own: shelf.get()?.styles()? })
}

#[tauri::command(async)]
pub fn save_style(shelf: Desk, id: &str, name: &str, style: Style) -> Result<()> {
    shelf.get()?.save_style(id, name, &style)
}

#[tauri::command(async)]
pub fn remove_style(shelf: Desk, id: &str) -> Result<()> {
    shelf.get()?.remove_style(id)
}

#[tauri::command(async)]
pub fn read_fonts(shelf: Desk) -> Result<Vec<String>> {
    Ok(shelf.get()?.font_families())
}

/// A drawing and its place in the picture.
#[derive(Serialize)]
pub struct Drawn {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    image: String,
}

fn drawn(picture: Option<cuebrook_draw::Picture>) -> Option<Drawn> {
    let picture = picture?;
    let image = format!("data:image/png;base64,{}", STANDARD.encode(picture.png()?));
    Some(Drawn { x: picture.x, y: picture.y, width: picture.width, height: picture.height, image })
}

#[tauri::command(async)]
#[allow(clippy::too_many_arguments, reason = "it is what the interface says about one picture")]
pub fn draw_caption(
    shelf: Desk,
    id: LayerId,
    beside: Option<LayerId>,
    style: Option<Style>,
    at: u64,
    width: u32,
    height: u32,
) -> Result<Option<Drawn>> {
    Ok(drawn(shelf.get()?.draw_caption(id, beside, style.as_ref(), at, (width, height))?))
}

#[tauri::command(async)]
pub fn draw_sample(
    shelf: Desk,
    text: &str,
    language: &str,
    style: Style,
    at: u64,
    width: u32,
    height: u32,
) -> Result<Option<Drawn>> {
    Ok(drawn(shelf.get()?.draw_sample(text, language, &style, at, (width, height))))
}

/// The most that goes in one answer. The window asks for the next part by itself.
const PART: u64 = 2 << 20;

/// Answers what the window asks of a film. The address has the number of a file of the library, and never a path:
/// `film/<id>` is the original, and `frame/<id>/<moment>` is a picture of the light preview.
pub fn film<R: Runtime>(app: &AppHandle<R>, ask: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let nothing = |status: StatusCode| {
        let answer = Response::builder().status(status).header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*");
        answer.body(Vec::new()).unwrap_or_default()
    };
    let path = ask.uri().path().trim_start_matches('/').to_owned();
    let parts: Vec<_> = path.split('/').collect();
    let Ok(library) = app.state::<Shelf>().get() else { return nothing(StatusCode::NOT_FOUND) };
    match parts[..] {
        ["frame", id, at] => {
            let (Ok(id), Ok(at)) = (id.parse::<MediaId>(), at.parse::<u64>()) else {
                return nothing(StatusCode::BAD_REQUEST);
            };
            match library.frame(id, at) {
                Ok(picture) => {
                    Response::builder().header(header::CONTENT_TYPE, "image/jpeg").body(picture).unwrap_or_default()
                }
                Err(_) => nothing(StatusCode::NOT_FOUND),
            }
        }
        _ => {
            let Some((path, kind)) = file_of(&library, &parts) else { return nothing(StatusCode::NOT_FOUND) };
            let range = ask.headers().get(header::RANGE).and_then(|range| range.to_str().ok());
            part_of(&path, kind, range).unwrap_or_else(|_| nothing(StatusCode::NOT_FOUND))
        }
    }
}

/// The file that an address plays, and its type.
fn file_of(library: &Library, parts: &[&str]) -> Option<(PathBuf, &'static str)> {
    match parts {
        ["film", id] => library.film(id.parse().ok()?).ok(),
        // The number after it only makes the address new, so the window does not show the piece of before.
        ["sample", _] => Some((library.sample_file(), "video/mp4")),
        _ => None,
    }
}

/// What plays a video on Linux reads only addresses of the web, so there the films come by one of this computer, that only the window knows
/// (docs/adr/0018-films-on-linux.md). When it does not start, the light preview is what is left.
pub fn films_by_the_web<R: Runtime>() -> TauriPlugin<R> {
    // An AppImage has the window inside, and not what plays a video, that has parts under the GPL. There, asking for a film stops the window for ever.
    if std::env::var_os("APPIMAGE").is_some() || std::env::var_os("APPDIR").is_some() {
        return tauri::plugin::Builder::new("films").js_init_script("window.cuebrookFilms = '';".to_owned()).build();
    }
    let app = Arc::new(OnceLock::<AppHandle<R>>::new());
    let known = Arc::clone(&app);
    let films = Films::start(Arc::new(move |parts: &[&str]| {
        let library = known.get()?.state::<Shelf>().get().ok()?;
        file_of(&library, parts)
    }));
    let plugin = tauri::plugin::Builder::new("films");
    let plugin = match &films {
        Ok(films) => plugin.js_init_script(format!("window.cuebrookFilms = {:?};", films.address())),
        Err(problem) => {
            eprintln!("The films will be light: {problem}");
            plugin
        }
    };
    plugin
        .setup(move |handle, _| {
            let _ = app.set(handle.clone());
            // It lives as long as the app.
            if let Ok(films) = films {
                handle.manage(films);
            }
            Ok(())
        })
        .build()
}

fn part_of(path: &std::path::Path, kind: &str, range: Option<&str>) -> std::io::Result<Response<Vec<u8>>> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    let Some((from, to)) = asked(range, size) else {
        let answer = Response::builder()
            .status(StatusCode::RANGE_NOT_SATISFIABLE)
            .header(header::CONTENT_RANGE, format!("bytes */{size}"));
        return Ok(answer.body(Vec::new()).unwrap_or_default());
    };
    file.seek(SeekFrom::Start(from))?;
    let mut bytes = Vec::new();
    file.take(to - from + 1).read_to_end(&mut bytes)?;
    let answer = Response::builder()
        .status(StatusCode::PARTIAL_CONTENT)
        .header(header::CONTENT_TYPE, kind)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, bytes.len())
        .header(header::CONTENT_RANGE, format!("bytes {from}-{to}/{size}"));
    Ok(answer.body(bytes).unwrap_or_default())
}

/// The first and the last byte to send. None when what was asked is not in the file.
fn asked(range: Option<&str>, size: u64) -> Option<(u64, u64)> {
    let last = size.checked_sub(1)?;
    let Some(range) = range else { return Some((0, last.min(PART - 1))) };
    let (from, to) = range.strip_prefix("bytes=")?.split(',').next()?.trim().split_once('-')?;
    let (from, to) = match (from.parse::<u64>(), to.parse::<u64>()) {
        (Ok(from), Ok(to)) => (from, to.min(last)),
        (Ok(from), Err(_)) => (from, last),
        // Only the end: the last so many bytes.
        (Err(_), Ok(count)) => (size.saturating_sub(count.max(1)), last),
        _ => return None,
    };
    (from <= to).then(|| (from, to.min(from + PART - 1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_of_a_film_is_inside_the_film() {
        for (range, size, wanted) in [
            (None, 100, Some((0, 99))),
            (Some("bytes=0-1"), 100, Some((0, 1))),
            (Some("bytes=10-"), 100, Some((10, 99))),
            (Some("bytes=-10"), 100, Some((90, 99))),
            (Some("bytes=50-900"), 100, Some((50, 99))),
            (Some("bytes=100-"), 100, None),
            (Some("bytes=9-3"), 100, None),
            (Some("lines=1-2"), 100, None),
            (None, 0, None),
            (Some("bytes=0-"), PART * 3, Some((0, PART - 1))),
        ] {
            assert_eq!(asked(range, size), wanted, "{range:?} {size}");
        }
    }
}
