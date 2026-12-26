use chardetng::EncodingDetector;
use serde_json::Value;

use crate::{Cue, Opened, SubtitleError, SubtitleFormat};

/// A film of three hours has some 200 KB. Nothing honest is near this.
const LARGEST: usize = 32 << 20;
const MOST_CUES: usize = 200_000;
/// A hundred hours. A time after this is a mistake of the file.
const LAST: u64 = 100 * 3_600_000;

/// The letters of a file, with what they were written in.
pub struct Encoding;

impl Encoding {
    pub fn decode(bytes: &[u8]) -> (String, String) {
        let encoding = encoding_rs::Encoding::for_bom(bytes).map(|(encoding, _)| encoding).unwrap_or_else(|| {
            if std::str::from_utf8(bytes).is_ok() {
                return encoding_rs::UTF_8;
            }
            let mut detector = EncodingDetector::new(chardetng::Iso2022JpDetection::Deny);
            detector.feed(bytes, true);
            detector.guess(None, chardetng::Utf8Detection::Allow)
        });
        let (text, ..) = encoding.decode(bytes);
        (text.replace("\r\n", "\n").replace('\r', "\n"), encoding.name().to_owned())
    }
}

/// `1:02:03,4`, `02:03.45` or `00:02:03:12` with frames, in milliseconds.
pub(crate) fn time(text: &str) -> Option<u64> {
    let text = text.trim();
    let (clock, rest) = text.split_once([',', '.']).unwrap_or((text, "0"));
    let parts = clock.split(':').map(|part| part.trim().parse::<u64>().ok()).collect::<Option<Vec<_>>>()?;
    let seconds = match parts[..] {
        [hours, minutes, seconds] if minutes < 60 && seconds < 60 => hours.checked_mul(3_600)? + minutes * 60 + seconds,
        [minutes, seconds] if seconds < 60 => minutes.checked_mul(60)? + seconds,
        _ => return None,
    };
    let digits: String = rest.trim().chars().take(3).collect();
    let part = digits.parse::<u64>().ok()? * 10_u64.pow(3 - u32::try_from(digits.len()).ok()?);
    seconds.checked_mul(1_000)?.checked_add(part).filter(|time| *time <= LAST)
}

/// Takes the marks out: `<i>`, `{\an8}` and the names of HTML. What they said about the look is not text.
fn plain(text: &str, braces: bool) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(|c| c == '<' || (braces && c == '{')) {
        out.push_str(&rest[..at]);
        let open = &rest[at..];
        let (first, inside) = open.split_at(1);
        let close = if first == "<" { '>' } else { '}' };
        // Only the marks that these formats have. "3 < 5" is not one, nor is a word that someone put between two of these signs.
        let name: String = inside.trim_start_matches('/').chars().take_while(char::is_ascii_alphabetic).collect();
        let known = ["i", "b", "u", "s", "font", "c", "v", "lang", "ruby", "rt", "span", "br"];
        let is_mark = close == '}'
            || known.contains(&name.to_lowercase().as_str())
            || inside.starts_with(|c: char| c.is_ascii_digit());
        match open.find(close).filter(|end| is_mark && *end < 400) {
            Some(end) => rest = &open[end + close.len_utf8()..],
            None => {
                out.push_str(&open[..1]);
                rest = &open[1..];
            }
        }
    }
    out.push_str(rest);
    let names = [("&lt;", "<"), ("&gt;", ">"), ("&nbsp;", " "), ("&quot;", "\""), ("&#39;", "'"), ("&amp;", "&")];
    let out = names.iter().fold(out, |out, (name, letter)| out.replace(name, letter));
    let lines: Vec<_> = out.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    lines.join("\n").chars().filter(|c| !c.is_control() || *c == '\n').collect()
}

fn blocks(text: &str) -> impl Iterator<Item = Vec<&str>> {
    let mut lines = text.lines().peekable();
    std::iter::from_fn(move || {
        while lines.next_if(|line| line.trim().is_empty()).is_some() {}
        let mut block = Vec::new();
        while let Some(line) = lines.next_if(|line| !line.trim().is_empty()) {
            block.push(line);
        }
        (!block.is_empty()).then_some(block)
    })
}

/// SRT and VTT: a line with an arrow, and the text under it. Some files forget the empty line, so the arrow is what counts.
fn arrows(text: &str, vtt: bool) -> (Vec<Cue>, usize) {
    let (mut cues, mut skipped) = (Vec::new(), 0);
    let mut open: Option<(u64, u64, Vec<&str>)> = None;
    let mut close = |open: &mut Option<(u64, u64, Vec<&str>)>| {
        if let Some((from, to, lines)) = open.take() {
            let said = lines.join("\n");
            let speaker = said.find("<v").and_then(|at| {
                let inside = &said[at + 2..said[at..].find('>')? + at];
                Some(inside.split_once(' ')?.1.trim().to_owned())
            });
            let text = plain(&said, !vtt);
            if text.is_empty() {
                return;
            }
            cues.push(Cue { from, to, text, speaker: speaker.filter(|_| vtt).unwrap_or_default() });
        }
    };
    for block in blocks(text) {
        let kind = block[0].trim();
        if vtt
            && ["NOTE", "STYLE", "REGION", "WEBVTT"].iter().any(|word| kind.starts_with(word))
            && !block.iter().any(|line| line.contains("-->"))
        {
            continue;
        }
        for (at, line) in block.iter().enumerate() {
            let Some((from, rest)) = line.split_once("-->") else {
                if let Some((.., lines)) = &mut open {
                    lines.push(line);
                }
                continue;
            };
            // The number of the next one was taken as the last line of this one.
            if at > 1
                && let Some((.., lines)) = &mut open
                && lines.last().is_some_and(|line| line.trim().parse::<u64>().is_ok())
            {
                lines.pop();
            }
            close(&mut open);
            let to = rest.split_whitespace().next().unwrap_or_default();
            match (time(from), time(to)) {
                (Some(from), Some(to)) if to > from => open = Some((from, to, Vec::new())),
                _ => skipped += 1,
            }
        }
        close(&mut open);
    }
    (cues, skipped)
}

/// `0:00:01.000,0:00:02.000` and the text under it.
fn sbv(text: &str) -> (Vec<Cue>, usize) {
    let (mut cues, mut skipped) = (Vec::new(), 0);
    for block in blocks(text) {
        let times = block[0].split_once(',').and_then(|(from, to)| Some((time(from)?, time(to)?)));
        match times {
            Some((from, to)) if to > from => {
                let text = plain(&block[1..].join("\n"), false);
                if !text.is_empty() {
                    cues.push(Cue { from, to, text, speaker: String::new() });
                }
            }
            _ => skipped += 1,
        }
    }
    (cues, skipped)
}

/// The lines `Dialogue:` of ASS and SSA, in the order that `Format:` says.
fn advanced(text: &str) -> (Vec<Cue>, usize) {
    let mut order: Vec<String> =
        ["layer", "start", "end", "style", "name", "marginl", "marginr", "marginv", "effect", "text"]
            .map(String::from)
            .to_vec();
    let (mut cues, mut skipped, mut events) = (Vec::new(), 0, false);
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            events = line.eq_ignore_ascii_case("[events]");
        }
        let Some((name, rest)) = line.split_once(':').filter(|_| events) else { continue };
        if name.eq_ignore_ascii_case("format") {
            order = rest.split(',').map(|name| name.trim().to_lowercase()).collect();
        }
        if !name.eq_ignore_ascii_case("dialogue") || order.is_empty() {
            continue;
        }
        // The text is the last one, and it can have commas.
        let fields: Vec<_> = rest.splitn(order.len(), ',').collect();
        let field = |name: &str| order.iter().position(|one| one == name).and_then(|at| fields.get(at)).copied();
        let (Some(from), Some(to), Some(said)) =
            (field("start").and_then(time), field("end").and_then(time), field("text"))
        else {
            skipped += 1;
            continue;
        };
        // Drawings are written in the place of the text.
        if to <= from || said.contains("\\p1") {
            skipped += 1;
            continue;
        }
        let text = plain(&said.replace("\\N", "\n").replace("\\n", "\n").replace("\\h", " "), true);
        if !text.is_empty() {
            let speaker = field("name").or_else(|| field("actor")).unwrap_or_default().trim().to_owned();
            cues.push(Cue { from, to, text, speaker });
        }
    }
    (cues, skipped)
}

/// The rows of a table, with commas or semicolons, as spreadsheets write them.
pub fn rows(text: &str) -> Vec<Vec<String>> {
    let comma = text.lines().next().is_some_and(|line| line.matches(';').count() > line.matches(',').count());
    let split = if comma { ';' } else { ',' };
    let (mut rows, mut row, mut cell, mut quoted) = (Vec::new(), Vec::new(), String::new(), false);
    let mut letters = text.chars().peekable();
    while let Some(c) = letters.next() {
        match c {
            '"' if quoted && letters.next_if_eq(&'"').is_some() => cell.push('"'),
            '"' if quoted || cell.is_empty() => quoted = !quoted,
            c if c == split && !quoted => row.push(std::mem::take(&mut cell)),
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            c => cell.push(c),
        }
    }
    row.push(cell);
    rows.push(row);
    rows.retain(|row| row.iter().any(|cell| !cell.trim().is_empty()));
    rows
}

fn table(text: &str) -> (Vec<Cue>, usize) {
    let rows = rows(text);
    let head: Vec<_> = rows.first().into_iter().flatten().map(|cell| cell.trim().to_lowercase()).collect();
    let find = |names: &[&str]| head.iter().position(|cell| names.contains(&cell.as_str()));
    let named = (find(&["start", "from", "início", "inicio"]), find(&["end", "to", "fim"]), find(&["text", "texto"]));
    let speaker = find(&["speaker", "falante"]);
    let (from, to, said, first) = match named {
        (Some(from), Some(to), Some(text)) => (from, to, text, 1),
        _ => (0, 1, 2, 0),
    };
    let (mut cues, mut skipped) = (Vec::new(), 0);
    for row in rows.iter().skip(first) {
        let cell = |at: usize| row.get(at).map(String::as_str);
        // A spreadsheet turns a text that looks like a formula into a text with this mark.
        let text = cell(said).map(|text| {
            plain(text.strip_prefix('\'').filter(|text| text.starts_with(['=', '+', '-', '@'])).unwrap_or(text), false)
        });
        match (cell(from).and_then(time), cell(to).and_then(time), text) {
            (Some(from), Some(to), Some(text)) if to > from && !text.is_empty() => {
                let speaker = speaker.and_then(cell).unwrap_or_default().trim().to_owned();
                cues.push(Cue { from, to, text, speaker });
            }
            _ => skipped += 1,
        }
    }
    (cues, skipped)
}

fn object(text: &str) -> Option<(Vec<Cue>, usize)> {
    let value: Value = serde_json::from_str(text).ok()?;
    let list = value
        .as_array()
        .or_else(|| ["cues", "segments", "subtitles"].iter().find_map(|name| value[*name].as_array()))?;
    let (mut cues, mut skipped) = (Vec::new(), 0);
    for one in list {
        // Milliseconds with our names, and seconds with the names that other programs use.
        let place = |ours: &str, others: &str| {
            let whole = one[ours].as_u64();
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "it is not negative, and has a limit"
            )]
            whole.or_else(|| {
                one[others]
                    .as_f64()
                    .filter(|time| (0.0..360_000.0).contains(time))
                    .map(|time| (time * 1_000.0).round() as u64)
            })
        };
        match (place("from", "start"), place("to", "end"), one["text"].as_str().map(|text| plain(text, false))) {
            (Some(from), Some(to), Some(text)) if to > from && to <= LAST && !text.is_empty() => {
                let speaker = one["speaker"].as_str().unwrap_or_default().trim().to_owned();
                cues.push(Cue { from, to, text, speaker });
            }
            _ => skipped += 1,
        }
    }
    Some((cues, skipped))
}

/// Reads a file of subtitles by what it has inside. Its name says nothing.
pub fn read(bytes: &[u8]) -> Result<Opened, SubtitleError> {
    if bytes.len() > LARGEST {
        return Err(SubtitleError::TooLarge);
    }
    let (text, encoding) = Encoding::decode(bytes);
    let start = text.trim_start_matches('\u{feff}').trim_start();
    let lower = start.chars().take(4_000).collect::<String>().to_lowercase();
    let (format, (mut cues, skipped)) = if start.starts_with("WEBVTT") {
        (SubtitleFormat::Vtt, arrows(start, true))
    } else if lower.contains("[script info]") || lower.contains("[events]") {
        let old = !lower.contains("v4+");
        (if old { SubtitleFormat::Ssa } else { SubtitleFormat::Ass }, advanced(start))
    } else if start.starts_with(['[', '{'])
        && let Some(found) = object(start)
    {
        (SubtitleFormat::Json, found)
    } else if start.contains("-->") {
        (SubtitleFormat::Srt, arrows(start, false))
    } else if start
        .lines()
        .next()
        .and_then(|line| line.split_once(','))
        .is_some_and(|(a, b)| time(a).is_some() && time(b).is_some())
    {
        (SubtitleFormat::Sbv, sbv(start))
    } else {
        let found = table(start);
        if found.0.is_empty() {
            return Err(if start.is_empty() { SubtitleError::Unknown } else { SubtitleError::NoTimes });
        }
        (SubtitleFormat::Csv, found)
    };
    if cues.is_empty() {
        return Err(SubtitleError::Unknown);
    }
    if cues.len() > MOST_CUES {
        return Err(SubtitleError::TooLarge);
    }
    cues.sort_by_key(|cue| cue.from);
    Ok(Opened { format, encoding, cues, skipped })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(from: u64, to: u64, text: &str) -> Cue {
        Cue { from, to, text: text.into(), speaker: String::new() }
    }

    #[test]
    fn times_of_every_format_are_the_same_moment() {
        for text in ["00:01:02,500", "1:02.5", "0:01:02.50", " 00:01:02.500 "] {
            assert_eq!(time(text), Some(62_500), "{text}");
        }
        for text in ["", "1", "0:61:00", "a:b", "99999999999999999999:00:00", "200:00:00", "1:2:3:4"] {
            assert_eq!(time(text), None, "{text}");
        }
    }

    #[test]
    fn a_careless_srt_is_still_read() {
        let text = "\u{feff}1\r\n00:00:01,000 --> 00:00:02,000 X1:3\r\n<i>Every river</i>\r\nkeeps a {\\an8}record.\r\n2\r\n00:00:03,000 --> 00:00:04,000\r\n3 < 5 &amp; more\r\n\r\n\r\n3\r\n00:00:09,000 --> 00:00:08,000\r\nbackwards\r\n\r\n4\r\n00:00:10,000 --> 00:00:11,000\r\n\r\n5\r\n00:00:12.0 --> 00:00:13.0\r\n1987\r\n";
        let opened = read(text.as_bytes()).unwrap();
        assert_eq!((opened.format, opened.skipped, opened.encoding.as_str()), (SubtitleFormat::Srt, 1, "UTF-8"));
        assert_eq!(
            opened.cues,
            [
                cue(1_000, 2_000, "Every river\nkeeps a record."),
                cue(3_000, 4_000, "3 < 5 & more"),
                cue(12_000, 13_000, "1987")
            ]
        );
    }

    #[test]
    fn old_encodings_are_found() {
        let text = "1\n00:00:01,000 --> 00:00:02,000\nA água não espera, São João já partiu às três.\n";
        let (latin, ..) = encoding_rs::WINDOWS_1252.encode(text);
        assert_eq!(read(&latin).unwrap().cues[0].text, "A água não espera, São João já partiu às três.");
        let russian = "1\n00:00:01,000 --> 00:00:02,000\nРека не ждёт, пока город решит, что делать дальше.\n";
        let (cyrillic, ..) = encoding_rs::WINDOWS_1251.encode(russian);
        assert_eq!(read(&cyrillic).unwrap().cues[0].text, "Река не ждёт, пока город решит, что делать дальше.");
        let wide: Vec<u8> = [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(read(&wide).unwrap().encoding, "UTF-16LE");
    }

    #[test]
    fn vtt_and_ass_say_who_speaks_and_drop_the_look() {
        let vtt = "WEBVTT - made here\n\nSTYLE\n::cue { color: red }\n\nNOTE nothing\n\nintro\n00:01.000 --> 00:02.000 align:start\n<v Marina Dias><b>And</b> who?</v>\n";
        let opened = read(vtt.as_bytes()).unwrap();
        assert_eq!(
            (opened.cues[0].speaker.as_str(), opened.cues[0].text.as_str(), opened.cues.len()),
            ("Marina Dias", "And who?", 1)
        );
        let ass = "[Script Info]\nScriptType: v4.00+\n[V4+ Styles]\nFormat: Name\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.50,Default,Tomás,0,0,0,,{\\i1}No.{\\i0}\\NNot now, not here.\nDialogue: 0,0:00:03.00,0:00:04.00,Default,,0,0,0,,{\\p1}m 0 0 l 9 9{\\p0}\nComment: 0,0:00:05.00,0:00:06.00,Default,,0,0,0,,hidden\n";
        let opened = read(ass.as_bytes()).unwrap();
        assert_eq!((opened.format, opened.skipped), (SubtitleFormat::Ass, 1));
        assert_eq!(opened.cues, [Cue { speaker: "Tomás".into(), ..cue(1_000, 2_500, "No.\nNot now, not here.") }]);
    }

    #[test]
    fn hostile_files_are_refused_and_never_stop_the_app() {
        assert_eq!(read(b""), Err(SubtitleError::Unknown));
        assert_eq!(read(b"just a letter to a friend"), Err(SubtitleError::NoTimes));
        assert_eq!(read(&vec![b'a'; LARGEST + 1]), Err(SubtitleError::TooLarge));
        for text in [
            "-->",
            "1\n-->\n-->",
            "[",
            "{\"cues\":[{\"from\":-1}]}",
            "[Events]\nFormat:\nDialogue: 0",
            "WEBVTT\n\n<v",
            "\"\"\",,\n\"",
            "<<<<{{{{",
            "00:00:01,000 --> 00:00:02,000\n<v x>\u{1b}[31m",
        ] {
            let _ = read(text.as_bytes());
        }
        // Bytes of anything at all.
        let mut seed = 7_u32;
        for size in 0..400 {
            let bytes: Vec<u8> = (0..size)
                .map(|_| {
                    seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                    b"0123456789:,.->\n<>{}\\[]\"Dialogue EventsWEBVTT\xE9\xFF"[(seed >> 16) as usize % 46]
                })
                .collect();
            let _ = read(&bytes);
        }
    }
}
