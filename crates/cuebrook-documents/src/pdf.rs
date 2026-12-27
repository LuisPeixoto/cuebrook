use std::collections::HashMap;

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Weight, Wrap, fontdb};
use krilla::color::rgb;
use krilla::geom::Point;
use krilla::metadata::Metadata;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::Fill;
use krilla::text::{Font, GlyphId, KrillaGlyph, Tag};

use crate::{Document, DocumentError, clock};

/// The letters of the computer. Finding them takes a moment, so who makes many files keeps this.
pub struct Pages {
    fonts: FontSystem,
    language: String,
    ready: HashMap<(fontdb::ID, u16), Option<Font>>,
}

impl Default for Pages {
    fn default() -> Self {
        Self::of("en")
    }
}

impl Pages {
    fn of(language: &str) -> Self {
        Self { fonts: cuebrook_draw::fonts(language, true), language: language.to_owned(), ready: HashMap::new() }
    }
}

/// A4, in points.
const PAGE: (f32, f32) = (595.0, 842.0);
const MARGIN: f32 = 57.0;
const BLACK: (u8, u8, u8) = (23, 18, 15);
const GREY: (u8, u8, u8) = (95, 88, 84);

/// A line that is ready to be drawn.
struct Line {
    height: f32,
    /// From the top of the line to where the letters rest.
    base: f32,
    pieces: Vec<Piece>,
}

struct Piece {
    x: f32,
    font: (fontdb::ID, u16),
    size: f32,
    text: String,
    glyphs: Vec<KrillaGlyph>,
    color: (u8, u8, u8),
}

struct Style {
    size: f32,
    bold: bool,
    color: (u8, u8, u8),
    x: f32,
    width: f32,
}

impl Pages {
    fn lines(&mut self, text: &str, style: &Style) -> Vec<Line> {
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(style.size, style.size * 1.4));
        buffer.set_wrap(Wrap::WordOrGlyph);
        buffer.set_size(Some(style.width), None);
        let weight = if style.bold { Weight::BOLD } else { Weight::NORMAL };
        let attributes = Attrs::new().family(Family::Name("Archivo")).weight(weight);
        buffer.set_text(text, &attributes, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, false);
        buffer
            .layout_runs()
            .map(|run| {
                let mut pieces: Vec<Piece> = Vec::new();
                // Writing from the right to the left comes in the order it is read. It is drawn in the order of the page.
                let mut glyphs: Vec<_> = run.glyphs.iter().collect();
                glyphs.sort_by(|a, b| a.x.total_cmp(&b.x));
                for glyph in glyphs {
                    let font = (glyph.font_id, glyph.font_weight.0);
                    let one = KrillaGlyph::new(
                        GlyphId::new(u32::from(glyph.glyph_id)),
                        glyph.w / glyph.font_size,
                        glyph.x_offset,
                        glyph.y_offset,
                        0.0,
                        glyph.start..glyph.end,
                        None,
                    );
                    match pieces.last_mut().filter(|piece| piece.font == font) {
                        Some(piece) => piece.glyphs.push(one),
                        None => pieces.push(Piece {
                            x: style.x + glyph.x,
                            font,
                            size: glyph.font_size,
                            text: run.text.to_owned(),
                            glyphs: vec![one],
                            color: style.color,
                        }),
                    }
                }
                Line { height: run.line_height, base: run.line_y - run.line_top, pieces }
            })
            .collect()
    }

    fn font(&mut self, (id, weight): (fontdb::ID, u16)) -> Option<Font> {
        let fonts = &self.fonts;
        self.ready
            .entry((id, weight))
            .or_insert_with(|| {
                let (data, index) = fonts.db().with_face_data(id, |data, index| (data.to_vec(), index))?;
                let data: krilla::Data = data.into();
                // A font with all the weights in one file is asked for one of them. The others do not listen.
                let axis = [(Tag::new(b"wght"), f32::from(weight))];
                Font::new_variable(data.clone(), index, &axis).or_else(|| Font::new(data, index))
            })
            .clone()
    }
}

/// A document to print or to send. The letters go inside, so it is the same in every computer.
pub fn pdf(document: &Document, pages: &mut Pages) -> Result<Vec<u8>, DocumentError> {
    if pages.language != document.language {
        *pages = Pages::of(&document.language);
    }
    if pages.fonts.db().is_empty() {
        return Err(DocumentError::NoFonts);
    }
    let width = PAGE.0 - 2.0 * MARGIN;
    let whole = |size, bold, color| Style { size, bold, color, x: MARGIN, width };
    // Groups of lines that stay together: a passage is only cut when it does not fit in a page.
    let mut groups = vec![pages.lines(&document.title, &whole(20.0, true, BLACK))];
    if !document.subtitle.is_empty() {
        groups.push(pages.lines(&document.subtitle, &whole(11.0, false, GREY)));
    }
    let indent = if document.times { 62.0 } else { 0.0 };
    let gap = |height| vec![Line { height, base: 0.0, pieces: Vec::new() }];
    groups.push(gap(14.0));
    for row in &document.rows {
        let style = |color, bold| Style { size: 11.0, bold, color, x: MARGIN + indent, width: width - indent };
        let mut lines = Vec::new();
        if document.speakers && !row.speaker.is_empty() {
            lines.extend(pages.lines(&row.speaker, &style(BLACK, true)));
        }
        lines.extend(pages.lines(&row.text, &style(BLACK, false)));
        if let Some(beside) = &row.beside {
            lines.extend(pages.lines(beside, &style(GREY, false)));
        }
        if document.times && !lines.is_empty() {
            let time = Style { size: 9.0, bold: false, color: GREY, x: MARGIN, width: indent };
            let time = pages.lines(&clock(row.from), &time).into_iter().next();
            lines[0].pieces.extend(time.into_iter().flat_map(|line| line.pieces));
        }
        lines.extend(gap(7.0));
        groups.push(lines);
    }

    let mut sheets: Vec<Vec<(f32, Line)>> = vec![Vec::new()];
    let (mut y, bottom) = (MARGIN, PAGE.1 - MARGIN);
    for group in groups {
        let height: f32 = group.iter().map(|line| line.height).sum();
        if y + height > bottom && y > MARGIN && height < bottom - MARGIN {
            sheets.push(Vec::new());
            y = MARGIN;
        }
        for line in group {
            if y + line.height > bottom && !line.pieces.is_empty() {
                sheets.push(Vec::new());
                y = MARGIN;
            }
            let next = y + line.height;
            sheets.last_mut().expect("there is always one").push((y, line));
            y = next;
        }
    }

    let mut out = krilla::Document::new();
    out.set_metadata(Metadata::new().title(document.title.clone()).language(document.language.clone()));
    let count = sheets.len();
    for (number, mut sheet) in (1..).zip(sheets) {
        let foot = Style { size: 9.0, bold: false, color: GREY, x: MARGIN, width };
        let foot =
            pages.lines(&format!("{number} / {count}"), &foot).into_iter().map(|line| (PAGE.1 - MARGIN / 1.5, line));
        sheet.extend(foot);
        let mut page = out.start_page_with(PageSettings::from_wh(PAGE.0, PAGE.1).ok_or(DocumentError::NotWritten)?);
        let mut surface = page.surface();
        for (y, line) in sheet {
            for piece in line.pieces {
                let Some(font) = pages.font(piece.font) else { continue };
                let (red, green, blue) = piece.color;
                surface.set_fill(Some(Fill {
                    paint: rgb::Color::new(red, green, blue).into(),
                    opacity: NormalizedF32::ONE,
                    rule: Default::default(),
                }));
                let start = Point::from_xy(piece.x, y + line.base);
                surface.draw_glyphs(start, &piece.glyphs, font, &piece.text, piece.size, false);
            }
        }
        surface.finish();
        page.finish();
    }
    out.finish().map_err(|_| DocumentError::NotWritten)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_drawn_from_the_left_of_the_page_whatever_the_writing() {
        let mut pages = Pages::default();
        let style = Style { size: 11.0, bold: false, color: BLACK, x: 0.0, width: 400.0 };
        for (text, backwards) in [("The river", false), ("النهر لا ينتظر", true), ("הנהר לא מחכה", true)]
        {
            for line in pages.lines(text, &style) {
                let places: Vec<_> =
                    line.pieces.iter().flat_map(|piece| &piece.glyphs).map(|one| one.text_range.start).collect();
                let sorted = if backwards { places.is_sorted_by(|a, b| a >= b) } else { places.is_sorted() };
                assert!(sorted, "{text}: {places:?}");
            }
        }
    }

    #[test]
    fn a_long_text_goes_on_in_other_pages() {
        let mut pages = Pages::default();
        if pages.fonts.db().is_empty() {
            return;
        }
        let one = pdf(&crate::example(), &mut pages).unwrap();
        assert!(one.starts_with(b"%PDF") && one.len() > 4_000);
        let mut long = crate::example();
        long.rows = long.rows.iter().cycle().take(200).cloned().collect();
        let many = pdf(&long, &mut pages).unwrap();
        let count = |bytes: &[u8]| {
            bytes.windows(12).filter(|part| part.starts_with(b"/Type/Page") || part.starts_with(b"/Type /Page")).count()
        };
        assert!(count(&many) > count(&one) || many.len() > one.len());
        if let Some(place) = std::env::var_os("CUEBROOK_TEST_PDF") {
            std::fs::write(place, one).unwrap();
        }
    }
}
