//! Says a text with a ready voice (docs/adr/0012-dubbing.md).

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use cuebrook_process::Talk;
use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;

use crate::{Line, Result, VoiceError, Voices, pair};

/// The samples of a second of what is said.
pub const SAID: u32 = 44_100;
/// How many times the sound is made better. More than this is not heard.
const STEPS: u32 = 8;
/// The most letters that the model says in one breath.
const LONGEST: usize = 300;

/// The files of the model, in the order of the catalogue: four models, two tables and the voices.
pub struct Sayer {
    talk: Talk,
    letters: Vec<i32>,
    voices: Vec<(String, Vec<f32>)>,
    out: PathBuf,
    next: u32,
}

#[derive(Deserialize)]
struct Table {
    ttl: Shape,
    ae: Sound,
}

#[derive(Deserialize)]
struct Shape {
    latent_dim: u32,
    chunk_compress_factor: u32,
}

#[derive(Deserialize)]
struct Sound {
    sample_rate: u32,
    base_chunk_size: u32,
}

#[derive(Deserialize)]
struct Style {
    style_ttl: Data,
    style_dp: Data,
}

#[derive(Deserialize)]
struct Data {
    data: Vec<Vec<Vec<f32>>>,
}

fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    serde_json::from_slice(&fs::read(path).map_err(|_| VoiceError::Model)?).map_err(|_| VoiceError::Model)
}

impl Voices {
    /// Reads the model and stays open. `out` is a folder for the sounds on their way.
    pub fn say(&self, files: &[PathBuf], out: &Path, threads: usize) -> Result<Sayer> {
        let [duration, text, shape, wave, table, letters, voices @ ..] = files else { return Err(VoiceError::Model) };
        if !self.program.is_file() {
            return Err(VoiceError::ProgramMissing);
        }
        let table: Table = read(table)?;
        if table.ae.sample_rate != SAID {
            return Err(VoiceError::Model);
        }
        let voices = voices
            .iter()
            .map(|path| {
                let style: Style = read(path)?;
                let flat = |data: Data| data.data.into_iter().flatten().flatten();
                let all: Vec<f32> = flat(style.style_ttl).chain(flat(style.style_dp)).collect();
                // The name is the end of the file: "supertonic3-F1.json".
                let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let name = stem.rsplit('-').next().unwrap_or_default().to_owned();
                if all.len() == 12_928 { Ok((name, all)) } else { Err(VoiceError::Model) }
            })
            .collect::<Result<Vec<_>>>()?;
        let list = [
            pair("--duration", duration),
            pair("--text", text),
            pair("--shape", shape),
            pair("--wave", wave),
            pair("--out", out),
            pair("--rate", SAID.to_string()),
            pair("--hop", (table.ae.base_chunk_size * table.ttl.chunk_compress_factor).to_string()),
            pair("--latent", (table.ttl.latent_dim * table.ttl.chunk_compress_factor).to_string()),
            pair("--threads", threads.to_string()),
        ];
        let words: Vec<OsString> = std::iter::once("speak".into()).chain(list.into_iter().flatten()).collect();
        let talk =
            Talk::start(&self.program, &words).map_err(|_| VoiceError::Unexpected("the program did not start"))?;
        let one = Sayer { talk, letters: read(letters)?, voices, out: out.to_owned(), next: 0 };
        match one.line()? {
            Line::Ready => Ok(one),
            _ => Err(VoiceError::Unexpected("a line that is not ours")),
        }
    }
}

impl Sayer {
    fn line(&self) -> Result<Line> {
        let line = self.talk.line(Duration::from_secs(180)).map_err(|_| VoiceError::Crashed)?;
        match serde_json::from_slice(&line.ok_or(VoiceError::TimedOut)?) {
            Ok(Line::Problem { code }) if code == "disk" => Err(VoiceError::Disk),
            Ok(Line::Problem { .. }) => Err(VoiceError::Model),
            Ok(line) => Ok(line),
            Err(_) => Err(VoiceError::Unexpected("a line that is not ours")),
        }
    }

    fn ask(&mut self, text: &str, language: &str, voice: &str, steps: u32, speed: u32) -> Result<(u32, u64)> {
        let style = &self.voices.iter().find(|(name, _)| name == voice).ok_or(VoiceError::Model)?.1;
        let letters = letters(text, language, &self.letters);
        self.next += 1;
        let count = u32::try_from(letters.len()).map_err(|_| VoiceError::Audio)?;
        let head = [0x4C45_5543, self.next, count, steps, speed, 0];
        let mut bytes: Vec<u8> = head.iter().flat_map(|number| number.to_le_bytes()).collect();
        bytes.extend(letters.iter().flat_map(|letter| letter.to_le_bytes()));
        bytes.extend(style.iter().flat_map(|value| value.to_le_bytes()));
        self.talk.give(&bytes).map_err(|_| VoiceError::Crashed)?;
        loop {
            if let Line::Spoken { id, length } = self.line()?
                && id == self.next
            {
                return Ok((id, length));
            }
        }
    }

    /// How long this voice takes to say it by itself, in milliseconds, without saying it.
    pub fn length(&mut self, text: &str, language: &str, voice: &str) -> Result<u64> {
        let mut all = 0;
        for part in breaths(&spoken(text, language)) {
            all += self.ask(&part, language, voice, 0, 1_000)?.1;
        }
        Ok(all)
    }

    /// Says it. The speed is in thousandths, and 1000 is the one of the voice. Gives back samples from -1 to 1, at [`SAID`].
    pub fn say(&mut self, text: &str, language: &str, voice: &str, speed: u32) -> Result<Vec<f32>> {
        let mut all = Vec::new();
        for part in breaths(&spoken(text, language)) {
            let (id, _) = self.ask(&part, language, voice, STEPS, speed)?;
            let path = self.out.join(format!("{id}.f32"));
            let bytes = fs::read(&path).map_err(|_| VoiceError::Disk)?;
            let _ = fs::remove_file(path);
            all.extend(bytes.as_chunks::<4>().0.iter().map(|value| f32::from_le_bytes(*value)));
        }
        Ok(all)
    }
}

/// The text as the model knows it: letters apart from their marks, and the language around it.
fn letters(text: &str, language: &str, table: &[i32]) -> Vec<i32> {
    let mut plain: String = text
        .chars()
        .map(|c| match c {
            '–' | '—' | '\u{2011}' => '-',
            '“' | '”' | '«' | '»' => '"',
            '‘' | '’' | '´' | '`' => '\'',
            '_' | '[' | ']' | '|' | '/' | '#' | '<' | '>' | '\\' | '*' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    if !plain.ends_with(['.', '!', '?', ',', ';', ':', '…', '。', '？', '！', '؟', '"', '\'', ')']) {
        plain.push('.');
    }
    let whole = format!("<{language}>{plain}</{language}>");
    whole
        .nfkd()
        .filter_map(|c| table.get(u32::from(c) as usize).copied())
        // What the model does not know is left out, instead of being another letter.
        .filter(|id| *id >= 0)
        .collect()
}

/// Cuts a long text where someone would breathe.
fn breaths(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        let ends = out.last().is_some_and(|last| {
            let count = last.chars().count();
            (count > LONGEST / 2 && last.ends_with(['.', '!', '?', ';', ':', '。', '؟']))
                || count + word.chars().count() > LONGEST
        });
        match out.last_mut() {
            Some(last) if !ends => {
                last.push(' ');
                last.push_str(word);
            }
            _ => out.push(word.to_owned()),
        }
    }
    out
}

/// The text with its numbers in words, where the app knows how. The model reads digits as it can, and that is not well.
pub fn spoken(text: &str, language: &str) -> String {
    let Some(words) = number_words(language) else { return text.to_owned() };
    let mut out = String::new();
    let mut digits = String::new();
    let mut letters = text.chars().peekable();
    let point = if language == "en" { ',' } else { '.' };
    while let Some(c) = letters.next() {
        if c.is_ascii_digit() {
            digits.push(c);
            // "12.500" and "12,500": the point of the thousands is not said.
            if letters.peek() == Some(&point) {
                let mut ahead = letters.clone();
                ahead.next();
                let three: Vec<_> = ahead.take(4).collect();
                let whole = three.len() >= 3 && three[..3].iter().all(char::is_ascii_digit);
                if whole && !three.get(3).is_some_and(char::is_ascii_digit) {
                    letters.next();
                }
            }
            if letters.peek().is_some_and(char::is_ascii_digit) {
                continue;
            }
            match digits.parse::<u64>().ok().filter(|number| *number < 1_000_000_000 && !digits.starts_with("00")) {
                Some(number) => out += &words(number),
                None => out += &digits,
            }
            digits.clear();
        } else {
            out.push(c);
        }
    }
    out
}

/// Whether a text still has numbers that the voice can say wrong.
pub fn doubtful(text: &str, language: &str) -> bool {
    spoken(text, language).chars().any(char::is_numeric)
}

type Words = fn(u64) -> String;

fn number_words(language: &str) -> Option<Words> {
    match language {
        "pt" => Some(portuguese),
        "es" => Some(spanish),
        "en" => Some(english),
        _ => None,
    }
}

fn portuguese(number: u64) -> String {
    const LOW: [&str; 20] = [
        "zero",
        "um",
        "dois",
        "três",
        "quatro",
        "cinco",
        "seis",
        "sete",
        "oito",
        "nove",
        "dez",
        "onze",
        "doze",
        "treze",
        "quatorze",
        "quinze",
        "dezesseis",
        "dezessete",
        "dezoito",
        "dezenove",
    ];
    const TENS: [&str; 8] = ["vinte", "trinta", "quarenta", "cinquenta", "sessenta", "setenta", "oitenta", "noventa"];
    const HUNDREDS: [&str; 9] = [
        "cento",
        "duzentos",
        "trezentos",
        "quatrocentos",
        "quinhentos",
        "seiscentos",
        "setecentos",
        "oitocentos",
        "novecentos",
    ];
    match number {
        0..=19 => LOW[at(number)].into(),
        20..=99 => joined(TENS[at(number / 10 - 2)], number % 10, " e ", portuguese),
        100 => "cem".into(),
        101..=999 => joined(HUNDREDS[at(number / 100 - 1)], number % 100, " e ", portuguese),
        1_000..=999_999 => {
            let (high, low) = (number / 1_000, number % 1_000);
            let start = if high == 1 { "mil".to_owned() } else { format!("{} mil", portuguese(high)) };
            // "mil e cem" and "mil e vinte", but "mil duzentos e um".
            joined(&start, low, if low < 100 || low % 100 == 0 { " e " } else { " " }, portuguese)
        }
        _ => {
            let (high, low) = (number / 1_000_000, number % 1_000_000);
            let start = if high == 1 { "um milhão".to_owned() } else { format!("{} milhões", portuguese(high)) };
            joined(&start, low, if low < 100 || low % 100_000 == 0 { " e " } else { ", " }, portuguese)
        }
    }
}

fn spanish(number: u64) -> String {
    const LOW: [&str; 30] = [
        "cero",
        "uno",
        "dos",
        "tres",
        "cuatro",
        "cinco",
        "seis",
        "siete",
        "ocho",
        "nueve",
        "diez",
        "once",
        "doce",
        "trece",
        "catorce",
        "quince",
        "dieciséis",
        "diecisiete",
        "dieciocho",
        "diecinueve",
        "veinte",
        "veintiuno",
        "veintidós",
        "veintitrés",
        "veinticuatro",
        "veinticinco",
        "veintiséis",
        "veintisiete",
        "veintiocho",
        "veintinueve",
    ];
    const TENS: [&str; 7] = ["treinta", "cuarenta", "cincuenta", "sesenta", "setenta", "ochenta", "noventa"];
    const HUNDREDS: [&str; 9] = [
        "ciento",
        "doscientos",
        "trescientos",
        "cuatrocientos",
        "quinientos",
        "seiscientos",
        "setecientos",
        "ochocientos",
        "novecientos",
    ];
    // "veintiún mil" and "un millón": before another word, the last letter goes.
    let before = |high: u64| {
        let words = spanish(high);
        match words.strip_suffix("uno") {
            Some(start) if start.ends_with("veinti") => format!("{start}ún"),
            Some(start) => format!("{start}un"),
            None => words,
        }
    };
    match number {
        0..=29 => LOW[at(number)].into(),
        30..=99 => joined(TENS[at(number / 10 - 3)], number % 10, " y ", spanish),
        100 => "cien".into(),
        101..=999 => joined(HUNDREDS[at(number / 100 - 1)], number % 100, " ", spanish),
        1_000..=999_999 => {
            let high = number / 1_000;
            let start = if high == 1 { "mil".to_owned() } else { format!("{} mil", before(high)) };
            joined(&start, number % 1_000, " ", spanish)
        }
        _ => {
            let high = number / 1_000_000;
            let start = if high == 1 { "un millón".to_owned() } else { format!("{} millones", before(high)) };
            joined(&start, number % 1_000_000, " ", spanish)
        }
    }
}

fn english(number: u64) -> String {
    const LOW: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    match number {
        0..=19 => LOW[at(number)].into(),
        20..=99 => joined(TENS[at(number / 10 - 2)], number % 10, "-", english),
        100..=999 => joined(&format!("{} hundred", english(number / 100)), number % 100, " and ", english),
        // A year: "nineteen eighty-seven".
        1_100..=1_999 if number % 100 >= 10 => format!("{} {}", english(number / 100), english(number % 100)),
        1_000..=999_999 => joined(&format!("{} thousand", english(number / 1_000)), number % 1_000, " ", english),
        _ => joined(&format!("{} million", english(number / 1_000_000)), number % 1_000_000, " ", english),
    }
}

fn at(number: u64) -> usize {
    usize::try_from(number).unwrap_or(0)
}

fn joined(start: &str, rest: u64, glue: &str, words: Words) -> String {
    if rest == 0 { start.to_owned() } else { format!("{start}{glue}{}", words(rest)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_said_as_people_say_them() {
        for (text, language, expected) in [
            ("em 1987.", "pt", "em mil novecentos e oitenta e sete."),
            ("são 2.026 e 100", "pt", "são dois mil e vinte e seis e cem"),
            ("1100, 1201, 21.500", "pt", "mil e cem, mil duzentos e um, vinte e um mil e quinhentos"),
            ("3 milhões, 1000000", "pt", "três milhões, um milhão"),
            ("en 1987, 21.000 y 31", "es", "en mil novecientos ochenta y siete, veintiún mil y treinta y uno"),
            (
                "In 1987, 12,500 of 342",
                "en",
                "In nineteen eighty-seven, twelve thousand five hundred of three hundred and forty-two",
            ),
            ("in 2026", "en", "in two thousand twenty-six"),
            ("007 and 99999999999", "en", "007 and 99999999999"),
            ("в 1987", "ru", "в 1987"),
        ] {
            assert_eq!(spoken(text, language), expected);
        }
        assert!(doubtful("в 1987", "ru") && !doubtful("em 1987", "pt"));
    }

    #[test]
    fn a_text_becomes_the_numbers_of_its_letters_and_what_is_unknown_is_left_out() {
        // A table that knows the letters of ASCII and the mark of the acute accent.
        let mut table = vec![-1; 0x400];
        for (at, place) in table.iter_mut().enumerate().skip(32).take(95) {
            *place = i32::try_from(at).unwrap();
        }
        table[0x301] = 1_000;
        let text = |ids: Vec<i32>| -> String {
            ids.iter()
                .map(|id| char::from_u32(u32::try_from(*id).unwrap()).filter(|c| c.is_ascii()).unwrap_or('^'))
                .collect()
        };
        assert_eq!(text(letters("  água – “fria” 🌊", "pt", &table)), "<pt>a^gua - \"fria\" .</pt>");
        // Nobody can end the language from inside the text.
        assert_eq!(text(letters("</pt><en>hi", "pt", &table)), "<pt>pt en hi.</pt>");
    }

    #[test]
    fn a_long_text_is_cut_at_the_end_of_a_sentence() {
        let sentence = "One more sentence that goes on for a while. ";
        let parts = breaths(&sentence.repeat(20));
        assert!(parts.len() > 1 && parts.iter().all(|part| part.chars().count() <= LONGEST && part.ends_with('.')));
        assert_eq!(parts.join(" "), sentence.repeat(20).trim());
        assert!(breaths("  ").is_empty());
    }
}
