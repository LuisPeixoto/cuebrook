//! Draws a subtitle at a moment. The preview and the final video call the same function, so what is seen is what comes out.

mod blur;

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::{Arc, OnceLock};

use cosmic_text::fontdb::{Database, FaceInfo, ID, Source};
use cosmic_text::{
    Align, Attrs, Buffer, CacheKeyFlags, Command, Fallback, Family, FontSystem, Metrics, PlatformFallback, Shaping,
    Style as Slant, SwashCache, SwashContent, Weight, Wrap,
};
use cuebrook_subtitles::{Animation, Color, Mode, Shown, Side, Spot, Style};
use tiny_skia::{FillRule, LineJoin, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke, Transform};
use unicode_script::Script;

/// The letters of the app, that are in every computer because they come inside. The pictures too: the ones of some systems are in a format
/// that only they read, and a subtitle has to look the same everywhere.
const OWN: [&[u8]; 3] = [
    include_bytes!("../fonts/Archivo-latin.ttf"),
    include_bytes!("../fonts/Archivo-latin-ext.ttf"),
    include_bytes!("../fonts/Twemoji.Mozilla.ttf"),
];
const EXTENDED: &str = "Archivo Ext";
const PICTURES: &str = "Twemoji Mozilla";

/// A drawing, and where it goes in the picture. The colours are multiplied by the opacity already.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    /// Red, green, blue and opacity of each point.
    pub pixels: Vec<u8>,
}

impl Picture {
    /// As a file that a window can show.
    pub fn png(&self) -> Option<Vec<u8>> {
        let size = tiny_skia::IntSize::from_wh(self.width, self.height)?;
        Pixmap::from_vec(self.pixels.clone(), size)?.encode_png().ok()
    }
}

/// Which letters come when the chosen font has none.
struct Order;

impl Fallback for Order {
    fn common_fallback(&self) -> &[&'static str] {
        static LIST: OnceLock<Vec<&'static str>> = OnceLock::new();
        LIST.get_or_init(|| {
            [EXTENDED, PICTURES].into_iter().chain(PlatformFallback.common_fallback().iter().copied()).collect()
        })
    }

    fn forbidden_fallback(&self) -> &[&'static str] {
        PlatformFallback.forbidden_fallback()
    }

    fn script_fallback(&self, script: Script, locale: &str) -> &[&'static str] {
        // The same letter is drawn in another way in each country. The first ones of the list are not in every computer, and a font without
        // some of them would mix two drawings in one sentence.
        match (script, locale) {
            (Script::Han, "ja") => &["Hiragino Sans", "Yu Gothic", "Noto Sans CJK JP", "Noto Sans JP"],
            (Script::Han, "ko") => &["Apple SD Gothic Neo", "Malgun Gothic", "Noto Sans CJK KR", "Noto Sans KR"],
            (Script::Han, "zh-TW" | "zh-HK") => {
                &["PingFang TC", "Heiti TC", "Microsoft JhengHei UI", "Noto Sans CJK TC", "Noto Sans TC"]
            }
            (Script::Han, _) => {
                &["PingFang SC", "Hiragino Sans GB", "Microsoft YaHei UI", "Noto Sans CJK SC", "Noto Sans SC"]
            }
            _ => PlatformFallback.script_fallback(script, locale),
        }
    }
}

/// The name of the language in the list above.
fn locale_of(language: &str) -> &'static str {
    let low = language.to_lowercase();
    match low.split(['-', '_']).next().unwrap_or_default() {
        "ja" => "ja",
        "ko" => "ko",
        "zh" | "yue" if ["hant", "tw", "hk", "mo"].iter().any(|part| low.contains(part)) => "zh-TW",
        _ => "zh-CN",
    }
}

/// The library only looks for letters among the fonts that have exactly the weight that was asked, and many families have no bold, or one of
/// another weight. The nearest face answers for the one that is missing.
fn fill_weights(db: &mut Database) {
    let mut families: HashMap<(String, u8, bool), Vec<FaceInfo>> = HashMap::new();
    for face in db.faces() {
        if let Some((name, _)) = face.families.first() {
            let normal = face.stretch == cosmic_text::fontdb::Stretch::Normal;
            let slant = face.style as u8;
            families.entry((name.clone(), slant, normal)).or_default().push(face.clone());
        }
    }
    for faces in families.values() {
        for wanted in [400_u16, 700] {
            if faces.iter().any(|face| face.weight.0 == wanted) {
                continue;
            }
            // Heavier is better for bold, and lighter for normal.
            let far = |face: &&FaceInfo| {
                let wrong = if wanted == 700 { face.weight.0 < 500 } else { face.weight.0 > 500 };
                (wrong, face.weight.0.abs_diff(wanted))
            };
            if let Some(near) = faces.iter().min_by_key(far) {
                db.push_face_info(FaceInfo { weight: cosmic_text::fontdb::Weight(wanted), ..near.clone() });
            }
        }
    }
}

/// The letters of the computer, with the ones of the app, in the order that is right for a language. `system` is false in the tests, that
/// have to give the same answer everywhere.
pub fn fonts(language: &str, system: bool) -> FontSystem {
    static WHOLE: OnceLock<Database> = OnceLock::new();
    static ALONE: OnceLock<Database> = OnceLock::new();
    let place = if system { &WHOLE } else { &ALONE };
    let db = place.get_or_init(|| {
        let mut db = Database::new();
        if system {
            db.load_system_fonts();
        }
        for font in OWN {
            db.load_font_source(Source::Binary(Arc::new(font)));
        }
        fill_weights(&mut db);
        db
    });
    FontSystem::new_with_locale_and_db_and_fallback(locale_of(language).into(), db.clone(), Order)
}

/// Draws in one language. Finding the letters of the computer takes a moment, so who draws many subtitles keeps this.
pub struct Drawer {
    fonts: FontSystem,
    cache: SwashCache,
    pictures: HashSet<ID>,
}

/// The part of the subtitle that is on screen, and how far its entrance went.
struct Now {
    text: String,
    beside: Option<String>,
    marked: Option<Range<usize>>,
    /// From 0 to 1.
    came: f32,
}

/// The place of each word in the text.
fn places(cue: &Shown) -> Vec<Option<Range<usize>>> {
    let mut from = 0;
    cue.words
        .iter()
        .map(|(word, ..)| {
            let word = word.trim();
            let at = cue.text[from..].find(word)? + from;
            from = at + word.len();
            (!word.is_empty()).then_some(at..from)
        })
        .collect()
}

fn now(cue: &Shown, style: &Style, at: u64) -> Option<Now> {
    if at < cue.from || at >= cue.to || cue.text.trim().is_empty() {
        return None;
    }
    let spoken = cue.words.iter().rposition(|(_, from, _)| *from <= at);
    let whole = Now { text: cue.text.clone(), beside: cue.beside.clone(), marked: None, came: 1.0 };
    let (now, since) = match style.mode {
        Mode::Sentence => (whole, cue.from),
        Mode::Highlight => {
            // Between two words the mark stays in the one before, but not over a silence.
            let marked =
                spoken.filter(|index| at < cue.words[*index].2 + 400).and_then(|index| places(cue)[index].clone());
            (Now { marked, ..whole }, cue.from)
        }
        Mode::Word => match spoken {
            Some(index) => {
                let (word, from, _) = &cue.words[index];
                (Now { text: word.trim().to_owned(), ..whole }, (*from).max(cue.from))
            }
            None if cue.words.is_empty() => (whole, cue.from),
            None => return None,
        },
    };
    #[allow(clippy::cast_precision_loss, reason = "an entrance has few milliseconds")]
    let came = if style.animation == Animation::None || style.entrance == 0 {
        1.0
    } else {
        // Half of the first moment, so the first picture of an entrance is not empty.
        ((at - since) as f32 + 20.0) / (style.entrance as f32 + 20.0)
    };
    Some(Now { came: came.min(1.0), ..now })
}

/// What is seen of a subtitle at a moment, as a number: while it is the same, so is the drawing. Zero is nothing.
pub fn state(cue: &Shown, style: &Style, at: u64) -> u64 {
    let style = style.safe();
    let Some(now) = now(cue, &style, at) else { return 0 };
    let marked = now.marked.map_or(0, |range| range.start as u64 + 1);
    let spoken =
        if style.mode == Mode::Word { cue.words.iter().rposition(|(_, from, _)| *from <= at).unwrap_or(0) } else { 0 };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a part of one")]
    let came = (now.came * 1_000.0) as u64;
    1 + came + marked * 2_000 + spoken as u64 * 2_000_000_000
}

fn solid(color: Color, opacity: f32) -> Paint<'static> {
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    let [red, green, blue] = color.0;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "it is between 0 and 255")]
    paint.set_color_rgba8(red, green, blue, (opacity.clamp(0.0, 1.0) * 255.0).round() as u8);
    paint
}

impl Drawer {
    pub fn new(language: &str, system: bool) -> Self {
        let fonts = fonts(language, system);
        let faces = fonts.db().faces().filter(|face| face.families.iter().any(|(name, _)| name == PICTURES));
        let pictures = faces.map(|face| face.id).collect();
        Self { fonts, cache: SwashCache::new(), pictures }
    }

    /// The families that a person can choose, in order.
    pub fn families(&self) -> Vec<String> {
        let mut list: Vec<_> = self
            .fonts
            .db()
            .faces()
            .filter_map(|face| face.families.first())
            .map(|(name, _)| name.clone())
            // The ones that start with a dot are of the system, for itself.
            .filter(|name| !name.starts_with('.') && name != EXTENDED && name != PICTURES)
            .collect();
        list.sort_by_key(|name| name.to_lowercase());
        list.dedup();
        list
    }

    /// The subtitle at this moment, in a picture of this size. None when there is nothing on screen.
    pub fn draw(&mut self, cue: &Shown, style: &Style, at: u64, width: u32, height: u32) -> Option<Picture> {
        let style = style.safe();
        let now = now(cue, &style, at)?;
        if !(16..=8_192).contains(&width) || !(16..=8_192).contains(&height) {
            return None;
        }
        #[allow(clippy::cast_precision_loss, reason = "a picture is much smaller than the limit")]
        let (wide, high) = (width as f32, height as f32);
        // A tall video has the width of a short one, and letters for it.
        let scale = wide.min(high) / 1_080.0;
        let size = style.size * scale;
        let line = size * style.line_height;
        let room = (wide * (1.0 - style.sides / 50.0)).max(size * 2.0);

        let family = if style.font.is_empty() { "Archivo".to_owned() } else { style.font.clone() };
        let slanted = self.fonts.db().faces().any(|face| {
            face.style != cosmic_text::fontdb::Style::Normal && face.families.iter().any(|(name, _)| *name == family)
        });
        let mut attributes = Attrs::new()
            .family(Family::Name(&family))
            .weight(if style.bold { Weight::BOLD } else { Weight::NORMAL })
            .letter_spacing(style.spacing / 100.0);
        if style.italic {
            attributes = if slanted {
                attributes.style(Slant::Italic)
            } else {
                attributes.cache_key_flags(CacheKeyFlags::FAKE_ITALIC)
            };
        }
        // One text after the other, and the second one is smaller.
        let small = attributes.clone().metrics(Metrics::new(size * 0.78, line * 0.82));
        let first = now.text.trim_end();
        let mut spans = vec![(first, attributes.clone())];
        if let Some(beside) = &now.beside {
            spans.push(("\n", attributes.clone()));
            spans.push((beside.trim(), small));
        }
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size, line));
        buffer.set_wrap(Wrap::WordOrGlyph);
        buffer.set_size(Some(room), None);
        let side = match style.side {
            Side::Left => Align::Left,
            Side::Center => Align::Center,
            Side::Right => Align::Right,
        };
        buffer.set_rich_text(spans, &attributes, Shaping::Advanced, Some(side));
        buffer.shape_until_scroll(&mut self.fonts, false);

        // Where each line of the text begins, because the buffer counts from each one.
        let starts: Vec<usize> = std::iter::once(0).chain(first.match_indices('\n').map(|(at, _)| at + 1)).collect();
        let mut block: Option<Rect> = None;
        let mut glyphs = Vec::new();
        let mut mark: Option<Rect> = None;
        let mut bottom = 0.0_f32;
        for run in buffer.layout_runs() {
            bottom = bottom.max(run.line_top + run.line_height);
            for glyph in run.glyphs {
                let start = starts.get(run.line_i).map(|start| start + glyph.start);
                let marked = start.is_some_and(|start| now.marked.as_ref().is_some_and(|range| range.contains(&start)));
                let place = Rect::from_xywh(glyph.x, run.line_top, glyph.w.max(0.1), run.line_height)?;
                let join = |all: Option<Rect>| all.map_or(Some(place), |all| all.join(&place));
                block = join(block);
                if marked {
                    mark = join(mark);
                }
                glyphs.push((
                    glyph.physical((0.0, 0.0), 1.0),
                    run.line_y,
                    glyph.x,
                    glyph.x_offset,
                    glyph.font_size,
                    marked,
                ));
            }
        }
        let block = block?;
        let shadow = f32::from(style.shadow) / 100.0;
        let outline = style.outline * scale;
        let padding = if style.background.is_some() { size * 0.3 } else { 0.0 };
        let around = (padding.max(outline + size * 0.28 * shadow) + size * 0.3).ceil();
        let (x, y) = (block.x() - around, -around);
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "it is never larger than the picture"
        )]
        let (w, h) = (
            (block.width() + around * 2.0).ceil().min(wide * 1.2) as u32,
            (bottom + around * 2.0).ceil().min(high * 1.2) as u32,
        );
        let mut canvas = Pixmap::new(w.max(1), h.max(1))?;
        let origin = Transform::from_translate(-x, -y);

        // The letters as shapes, to be filled and to have an outline. The ones that are pictures are drawn as they come.
        let mut letters = PathBuilder::new();
        let mut spoken = PathBuilder::new();
        let mut drawn = Vec::new();
        for (glyph, base, left, offset, font_size, marked) in glyphs {
            let place = Transform::from_translate(left + offset * font_size, base);
            let into = if marked { &mut spoken } else { &mut letters };
            match self.cache.get_outline_commands(&mut self.fonts, glyph.cache_key) {
                Some(commands) if !commands.is_empty() && !self.pictures.contains(&glyph.cache_key.font_id) => {
                    if let Some(path) = shape(commands).and_then(|path| path.transform(place)) {
                        into.push_path(&path);
                    }
                }
                _ => drawn.push((glyph, base)),
            }
        }
        let (letters, spoken) = (letters.finish(), spoken.finish());
        let both: Vec<&Path> = letters.iter().chain(&spoken).collect();
        let stroke = Stroke { width: outline * 2.0, line_join: LineJoin::Round, ..Stroke::default() };

        if let Some(color) = style.background {
            let ground = Rect::from_xywh(
                block.x() - padding,
                -padding * 0.35,
                block.width() + padding * 2.0,
                bottom + padding * 0.7,
            )?;
            canvas.fill_rect(ground, &solid(color, f32::from(style.background_opacity) / 100.0), origin, None);
        }
        let opacity = f32::from(style.opacity) / 100.0;
        if style.shadow > 0 {
            let mut under = Pixmap::new(canvas.width(), canvas.height())?;
            let ink = solid(Color([0, 0, 0]), 0.35 + 0.6 * shadow);
            for path in &both {
                under.fill_path(path, &ink, FillRule::Winding, origin, None);
                if outline > 0.0 {
                    under.stroke_path(path, &ink, &stroke, origin, None);
                }
            }
            blur::soften(&mut under, size * 0.09 * shadow);
            let down = Transform::from_translate(0.0, size * 0.05 * (1.0 + shadow));
            let how = PixmapPaint { opacity, ..PixmapPaint::default() };
            canvas.draw_pixmap(0, 0, under.as_ref(), &how, down, None);
        }
        if outline > 0.0 {
            for path in &both {
                canvas.stroke_path(path, &solid(style.outline_color, opacity), &stroke, origin, None);
            }
        }
        // The word that is being said has a box of its own when the letters can be read over it.
        if let Some(mark) = mark {
            let (more, less) = (size * 0.12, (line - size * 1.12).max(0.0) / 2.0);
            let place = Rect::from_xywh(
                mark.x() - more,
                mark.y() + less,
                mark.width() + more * 2.0,
                mark.height() - less * 2.0,
            )?;
            canvas.fill_rect(place, &solid(style.highlight, opacity), origin, None);
        }
        let color = style.color_of(cue.tone);
        if let Some(path) = &letters {
            canvas.fill_path(path, &solid(color, opacity), FillRule::Winding, origin, None);
        }
        if let Some(path) = &spoken {
            // Over the box, the letters are dark or light, whichever is read better.
            let ink = if style.highlight.light() > 105 { Color([0x17, 0x12, 0x0F]) } else { Color([0xFF, 0xFF, 0xFF]) };
            canvas.fill_path(path, &solid(ink, opacity), FillRule::Winding, origin, None);
        }
        for (glyph, base) in drawn {
            #[allow(clippy::cast_possible_truncation, reason = "it is a place inside the picture")]
            let (left, top) = ((glyph.x as f32 - x).round() as i32, (glyph.y as f32 + base - y).round() as i32);
            self.emoji(&mut canvas, glyph.cache_key, left, top, opacity);
        }

        let lift = match style.animation {
            Animation::Rise => size * 0.35 * (1.0 - ease(now.came)),
            _ => 0.0,
        };
        let edge = high * style.margin / 100.0;
        let top = match style.spot {
            Spot::Top => edge + padding * 0.35,
            Spot::Middle => (high - bottom) / 2.0,
            Spot::Bottom => high - edge - bottom - padding * 0.35,
        };
        let left = (wide - room) / 2.0;
        if now.came < 1.0 {
            canvas = entrance(&canvas, style.animation, ease(now.came))?;
        }
        #[allow(clippy::cast_possible_truncation, reason = "it is a place near the picture")]
        Some(Picture {
            x: (left + x).round() as i32,
            y: (top + y + lift).round() as i32,
            width: canvas.width(),
            height: canvas.height(),
            pixels: canvas.take(),
        })
    }

    fn emoji(&mut self, canvas: &mut Pixmap, key: cosmic_text::CacheKey, left: i32, top: i32, opacity: f32) {
        let Some(image) = self.cache.get_image(&mut self.fonts, key) else { return };
        if image.content != SwashContent::Color {
            return;
        }
        let (width, height) = (image.placement.width, image.placement.height);
        let points: Vec<u8> = image
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|point| {
                let over = u16::from(point[3]);
                #[allow(clippy::cast_possible_truncation, reason = "a part of 255")]
                let part = |value: u8| (u16::from(value) * over / 255) as u8;
                [part(point[0]), part(point[1]), part(point[2]), point[3]]
            })
            .collect();
        let size = tiny_skia::IntSize::from_wh(width, height);
        if let Some(picture) = size.and_then(|size| Pixmap::from_vec(points, size)) {
            let how = PixmapPaint { opacity, ..PixmapPaint::default() };
            let (x, y) = (left + image.placement.left, top - image.placement.top);
            canvas.draw_pixmap(x, y, picture.as_ref(), &how, Transform::identity(), None);
        }
    }
}

/// Fast at the start and slow at the end.
fn ease(at: f32) -> f32 {
    1.0 - (1.0 - at).powi(3)
}

fn entrance(whole: &Pixmap, animation: Animation, came: f32) -> Option<Pixmap> {
    let mut out = Pixmap::new(whole.width(), whole.height())?;
    let how = PixmapPaint { opacity: came, quality: tiny_skia::FilterQuality::Bilinear, ..PixmapPaint::default() };
    #[allow(clippy::cast_precision_loss, reason = "a picture is much smaller than the limit")]
    let (x, y) = (whole.width() as f32 / 2.0, whole.height() as f32 / 2.0);
    let place = if animation == Animation::Pop {
        let size = 0.7 + 0.3 * came;
        Transform::from_translate(-x, -y).post_scale(size, size).post_translate(x, y)
    } else {
        Transform::identity()
    };
    out.draw_pixmap(0, 0, whole.as_ref(), &how, place, None);
    Some(out)
}

fn shape(commands: &[Command]) -> Option<Path> {
    let mut path = PathBuilder::new();
    for command in commands {
        // The font counts up, and the picture counts down.
        match command {
            Command::MoveTo(to) => path.move_to(to.x, -to.y),
            Command::LineTo(to) => path.line_to(to.x, -to.y),
            Command::QuadTo(by, to) => path.quad_to(by.x, -by.y, to.x, -to.y),
            Command::CurveTo(a, b, to) => path.cubic_to(a.x, -a.y, b.x, -b.y, to.x, -to.y),
            Command::Close => path.close(),
        }
    }
    path.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(text: &str) -> Shown {
        let count = text.split_whitespace().count() as u64;
        let words = text
            .split_whitespace()
            .zip(0..)
            .map(|(word, at): (&str, u64)| (word.into(), 1_000 + at * 400, 1_400 + at * 400));
        Shown {
            from: 1_000,
            to: 1_000 + count * 400 + 600,
            text: text.into(),
            words: words.collect(),
            ..Shown::default()
        }
    }

    fn has(picture: &Picture, wanted: [u8; 3]) -> usize {
        picture.pixels.as_chunks::<4>().0.iter().filter(|point| point[3] == 255 && point[..3] == wanted).count()
    }

    #[test]
    fn it_is_on_screen_only_in_its_time_and_place() {
        let mut drawer = Drawer::new("pt-BR", false);
        let (cue, style) = (cue("Então a água decidiu."), Style::default());
        assert_eq!(drawer.draw(&cue, &style, 999, 1920, 1080), None);
        assert_eq!(drawer.draw(&cue, &style, cue.to, 1920, 1080), None);
        let low = drawer.draw(&cue, &style, 1_500, 1920, 1080).unwrap();
        let (middle, end) = (low.x + low.width as i32 / 2, low.y + low.height as i32);
        assert!((950..=970).contains(&middle), "{middle}");
        assert!(low.y > 900 && end < 1080 + 20, "{} {end}", low.y);
        let high = drawer.draw(&cue, &Style { spot: Spot::Top, ..style.clone() }, 1_500, 1920, 1080).unwrap();
        assert!(high.y < 80);
        // The same picture, smaller: everything has half of the size.
        let half = drawer.draw(&cue, &style, 1_500, 960, 540).unwrap();
        assert!((half.width * 2).abs_diff(low.width) < 30, "{} {}", half.width, low.width);
    }

    #[test]
    fn the_word_that_is_said_is_marked_and_moves() {
        let mut drawer = Drawer::new("pt-BR", false);
        let style = Style { mode: Mode::Highlight, ..Style::default() };
        let cue = cue("Então a água decidiu.");
        let place = |picture: &Picture| {
            let wide = picture.width as usize;
            let found =
                picture.pixels.as_chunks::<4>().0.iter().position(|point| point[..3] == [0xF2, 0x45, 0x2D]).unwrap();
            found % wide
        };
        let first = place(&drawer.draw(&cue, &style, 1_100, 1920, 1080).unwrap());
        let third = place(&drawer.draw(&cue, &style, 1_900, 1920, 1080).unwrap());
        assert!(third > first + 100, "{first} {third}");
        let alone = Style { mode: Mode::Word, ..Style::default() };
        let short = drawer.draw(&cue, &alone, 1_500, 1920, 1080).unwrap();
        let long = drawer.draw(&cue, &alone, 2_300, 1920, 1080).unwrap();
        assert!(short.width < long.width, "one word at a time");
    }

    #[test]
    fn every_choice_changes_the_drawing() {
        let mut drawer = Drawer::new("pt-BR", false);
        let plain = Style { background: None, ..Style::default() };
        let cue = Shown { tone: Some(2), ..cue("A água.") };
        let mut draw = |style: &Style, at| drawer.draw(&cue, style, at, 1920, 1080).unwrap();
        let base = draw(&plain, 1_500);
        assert!(has(&base, [255, 255, 255]) > 500);
        for style in [
            Style { bold: false, ..plain.clone() },
            Style { italic: true, ..plain.clone() },
            Style { size: 60.0, ..plain.clone() },
            Style { outline: 4.0, ..plain.clone() },
            Style { shadow: 80, ..plain.clone() },
            Style { spacing: 10.0, ..plain.clone() },
            Style { opacity: 50, ..plain.clone() },
            Style { by_speaker: true, ..plain.clone() },
            Style { side: Side::Left, ..plain.clone() },
            Style { background: Some(Color([200, 0, 0])), ..plain.clone() },
        ] {
            assert_ne!(draw(&style, 1_500), base, "{style:?}");
        }
        for animation in [Animation::Fade, Animation::Rise, Animation::Pop] {
            let style = Style { animation, entrance: 200, ..plain.clone() };
            assert_ne!(draw(&style, 1_010), draw(&style, 1_100), "{animation:?}");
            assert_eq!(draw(&style, 1_500), base, "{animation:?} ends in the plain drawing");
        }
    }

    #[test]
    fn a_picture_among_the_letters_has_its_colours() {
        let mut drawer = Drawer::new("en", false);
        let plain = Style { background: None, ..Style::default() };
        let one = drawer.draw(&cue("Hi 🙂"), &plain, 1_500, 1920, 1080).unwrap();
        let yellow = one
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|point| point[0] > 220 && point[1] > 170 && point[2] < 120)
            .count();
        assert!(yellow > 200, "{yellow}");
    }

    #[test]
    fn odd_texts_and_sizes_never_stop_it() {
        let mut drawer = Drawer::new("pt-BR", false);
        for text in ["", " ", "\n\n", "🙂", "\u{200F}", &"a".repeat(2_000), "a\n\nb"] {
            for (width, height) in [(16, 16), (1_080, 1_920), (0, 0), (9_000, 10)] {
                let _ = drawer.draw(
                    &cue(text),
                    &Style { font: "Nothing".into(), ..Style::default() },
                    1_100,
                    width,
                    height,
                );
            }
        }
    }

    /// To be looked at by a person. The letters are the ones of this computer.
    #[test]
    #[ignore = "writes a picture for someone to look at"]
    fn a_sheet_of_styles_and_writings() {
        let mut drawer = Drawer::new("zh-Hans", true);
        let mut sheet = Pixmap::new(1_920, 1_500).unwrap();
        sheet.fill(tiny_skia::Color::from_rgba8(0x5C, 0x6B, 0x70, 255));
        let texts = [
            "Então a água\ndecidiu.",
            "النهر لا ينتظر قرار المدينة.",
            "河流不会等城市做决定。",
            "नदी इंतज़ार नहीं करती 🙂",
            "Žluťoučký kůň",
        ];
        for (row, (_, style)) in Style::ready().into_iter().enumerate() {
            for (column, text) in texts.iter().enumerate() {
                let cue = Shown {
                    tone: Some(column as u8 + 1),
                    beside: (row == 0 && column == 0).then(|| "So the water decided.".into()),
                    ..cue(text)
                };
                let style = Style { sides: 2.0, ..style.clone() };
                if let Some(one) = drawer.draw(&cue, &style, 1_450, 760, 600) {
                    let size = tiny_skia::IntSize::from_wh(one.width, one.height).unwrap();
                    let picture = Pixmap::from_vec(one.pixels, size).unwrap();
                    let x = column as i32 * 384 + 192 - one.width as i32 / 2;
                    sheet.draw_pixmap(
                        x,
                        row as i32 * 290 + 60,
                        picture.as_ref(),
                        &PixmapPaint::default(),
                        Transform::identity(),
                        None,
                    );
                }
            }
        }
        std::fs::write(std::env::var("CUEBROOK_TEST_SHEET").unwrap(), sheet.encode_png().unwrap()).unwrap();
    }
}
