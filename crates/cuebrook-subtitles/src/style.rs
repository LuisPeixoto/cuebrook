use serde::{Deserialize, Serialize};

/// A colour with its three parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color(pub [u8; 3]);

impl Serialize for Color {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let [red, green, blue] = self.0;
        to.serialize_str(&format!("#{red:02X}{green:02X}{blue:02X}"))
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let text = String::deserialize(from)?;
        let hex = text.strip_prefix('#').filter(|hex| hex.len() == 6 && hex.is_ascii());
        let part = |at: usize| hex.and_then(|hex| u8::from_str_radix(&hex[at..at + 2], 16).ok());
        match (part(0), part(2), part(4)) {
            (Some(red), Some(green), Some(blue)) => Ok(Self([red, green, blue])),
            _ => Err(serde::de::Error::custom("not a colour")),
        }
    }
}

impl Color {
    /// How bright it is for the eye, from 0 to 255.
    pub fn light(self) -> u32 {
        let [red, green, blue] = self.0.map(u32::from);
        (red * 299 + green * 587 + blue * 114) / 1_000
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    #[default]
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Spot {
    Top,
    Middle,
    #[default]
    Bottom,
}

/// What of the subtitle is on screen at each moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Sentence,
    /// One word at a time.
    Word,
    /// The whole sentence, with the word that is being said in another colour.
    Highlight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Animation {
    #[default]
    None,
    Fade,
    /// It appears and goes up a little.
    Rise,
    /// It grows to its size.
    Pop,
}

/// How a subtitle looks. Sizes are in pixels of a picture with 1080 lines, and grow with it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Style {
    pub font: String,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub side: Side,
    pub color: Color,
    /// Of the letters, from 0 to 100.
    pub opacity: u8,
    pub outline: f32,
    pub outline_color: Color,
    /// From nothing to a strong one, 0 to 100.
    pub shadow: u8,
    pub background: Option<Color>,
    pub background_opacity: u8,
    /// Between the letters, in hundredths of their size.
    pub spacing: f32,
    pub line_height: f32,
    pub spot: Spot,
    /// In hundredths of the height and of the width of the picture.
    pub margin: f32,
    pub sides: f32,
    pub mode: Mode,
    pub highlight: Color,
    pub animation: Animation,
    /// Milliseconds of the animation.
    pub entrance: u32,
    pub by_speaker: bool,
}

const WHITE: Color = Color([0xFF, 0xFF, 0xFF]);
const INK: Color = Color([0x17, 0x12, 0x0F]);
const SIGNAL: Color = Color([0xF2, 0x45, 0x2D]);

impl Default for Style {
    fn default() -> Self {
        Self {
            font: "Archivo".into(),
            size: 44.0,
            bold: true,
            italic: false,
            side: Side::Center,
            color: WHITE,
            opacity: 100,
            outline: 0.0,
            outline_color: INK,
            shadow: 0,
            background: Some(Color([0, 0, 0])),
            background_opacity: 78,
            spacing: 0.0,
            line_height: 1.35,
            spot: Spot::Bottom,
            margin: 6.0,
            sides: 10.0,
            mode: Mode::Sentence,
            highlight: SIGNAL,
            animation: Animation::None,
            entrance: 120,
            by_speaker: false,
        }
    }
}

/// The colours of the speakers over a dark ground, and over a light one. They are the ones of the design system.
const ON_DARK: [Color; 6] = [
    Color([0x86, 0xBD, 0xF5]),
    Color([0xFF, 0x8C, 0x78]),
    Color([0x8F, 0xD3, 0xA6]),
    Color([0xC9, 0xA6, 0xF5]),
    Color([0xED, 0xC2, 0x6A]),
    Color([0x7F, 0xD3, 0xC7]),
];
const ON_LIGHT: [Color; 6] = [
    Color([0x0B, 0x5C, 0xAD]),
    Color([0xC0, 0x2C, 0x17]),
    Color([0x1D, 0x6B, 0x3A]),
    Color([0x6B, 0x3F, 0xA0]),
    Color([0x85, 0x54, 0x00]),
    Color([0x00, 0x69, 0x5C]),
];

impl Style {
    /// The styles that come with the app, by their names.
    pub fn ready() -> [(&'static str, Self); 5] {
        let plain = Self { background: None, ..Self::default() };
        [
            ("documentary", Self::default()),
            ("cinema", Self { color: Color([0xFF, 0xE0, 0x4A]), bold: false, shadow: 60, ..plain.clone() }),
            ("outline", Self { outline: 4.0, size: 48.0, ..plain.clone() }),
            (
                "highlight",
                Self {
                    mode: Mode::Highlight,
                    animation: Animation::Rise,
                    outline: 3.0,
                    shadow: 50,
                    size: 56.0,
                    ..plain
                },
            ),
            (
                "speakers",
                Self {
                    by_speaker: true,
                    background: Some(WHITE),
                    background_opacity: 100,
                    color: INK,
                    ..Self::default()
                },
            ),
        ]
    }

    /// The same style, with every number where it can be drawn.
    #[must_use]
    pub fn safe(&self) -> Self {
        let number = |value: f32, least: f32, most: f32, other: f32| {
            if value.is_finite() { value.clamp(least, most) } else { other }
        };
        Self {
            font: self.font.chars().filter(|c| !c.is_control()).take(100).collect(),
            size: number(self.size, 12.0, 300.0, 44.0),
            outline: number(self.outline, 0.0, 30.0, 0.0),
            spacing: number(self.spacing, -10.0, 100.0, 0.0),
            line_height: number(self.line_height, 0.8, 3.0, 1.35),
            margin: number(self.margin, 0.0, 45.0, 6.0),
            sides: number(self.sides, 0.0, 40.0, 10.0),
            opacity: self.opacity.min(100),
            background_opacity: self.background_opacity.min(100),
            shadow: self.shadow.min(100),
            entrance: self.entrance.min(2_000),
            ..self.clone()
        }
    }

    /// The colour of the letters of this speaker.
    pub fn color_of(&self, tone: Option<u8>) -> Color {
        let Some(tone) = tone.filter(|_| self.by_speaker) else { return self.color };
        let ground = self.background.filter(|_| self.background_opacity > 40);
        let list = if ground.is_some_and(|color| color.light() > 140) { ON_LIGHT } else { ON_DARK };
        list[usize::from(tone.max(1) - 1) % list.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_style_of_another_version_still_opens() {
        let style: Style = serde_json::from_str("{\"size\": 60, \"color\": \"#FFE04A\", \"new\": 1}").unwrap();
        assert_eq!((style.size, style.color, style.line_height), (60.0, Color([0xFF, 0xE0, 0x4A]), 1.35));
        assert!(serde_json::from_str::<Style>("{\"color\": \"red\"}").is_err());
        let again: Style = serde_json::from_str(&serde_json::to_string(&style).unwrap()).unwrap();
        assert_eq!(again, style);
        let odd = Style { size: f32::NAN, margin: 900.0, ..Style::default() }.safe();
        assert_eq!((odd.size, odd.margin), (44.0, 45.0));
    }

    #[test]
    fn speakers_are_read_over_any_ground() {
        for (name, style) in Style::ready() {
            let style = Style { by_speaker: true, ..style };
            for tone in 1..=6 {
                let letters = style.color_of(Some(tone)).light();
                let ground = style.background.map_or(60, Color::light);
                assert!(letters.abs_diff(ground) > 60, "{name} {tone}");
            }
        }
    }
}
