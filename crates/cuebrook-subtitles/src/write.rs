use std::fmt::Write as _;

use serde_json::json;

use crate::{Animation, Color, Cue, Mode, Shown, Side, Spot, Style, SubtitleFormat};

fn clock(at: u64, comma: char, digits: usize) -> String {
    let (hours, minutes, seconds) = (at / 3_600_000, at / 60_000 % 60, at / 1_000 % 60);
    let part = format!("{:03}", at % 1_000);
    format!("{hours:02}:{minutes:02}:{seconds:02}{comma}{}", &part[..digits])
}

/// ASS counts hundredths. The time is rounded, so two that touch still touch.
fn hundredths(at: u64) -> String {
    clock((at + 5) / 10 * 10, '.', 2).trim_start_matches('0').to_owned().replacen(
        ':',
        "0:",
        usize::from(at < 3_600_000),
    )
}

fn cell(text: &str) -> String {
    // What a spreadsheet would run as a formula is kept as text.
    let text = if text.starts_with(['=', '+', '-', '@', '\t']) { format!("'{text}") } else { text.to_owned() };
    if text.contains([',', '"', '\n', ';']) { format!("\"{}\"", text.replace('"', "\"\"")) } else { text }
}

/// Writes subtitles in a format. The look goes apart, for the formats that have one.
pub fn write(cues: &[Cue], format: SubtitleFormat) -> String {
    let mut out = String::new();
    match format {
        SubtitleFormat::Vtt => out.push_str("WEBVTT\n\n"),
        SubtitleFormat::Csv => out.push_str("start,end,speaker,text\r\n"),
        SubtitleFormat::Json => {
            return serde_json::to_string_pretty(&json!({ "cues": cues })).unwrap_or_default() + "\n";
        }
        SubtitleFormat::Ass | SubtitleFormat::Ssa => out.push_str(&head(format)),
        SubtitleFormat::Srt | SubtitleFormat::Sbv | SubtitleFormat::Txt => {}
    }
    for (index, cue) in cues.iter().enumerate() {
        let Cue { from, to, text, speaker } = cue;
        // An empty line would end the subtitle in the middle.
        let text = text.lines().filter(|line| !line.trim().is_empty()).collect::<Vec<_>>().join("\n");
        let _ = match format {
            SubtitleFormat::Srt => {
                write!(out, "{}\n{} --> {}\n{text}\n\n", index + 1, clock(*from, ',', 3), clock(*to, ',', 3))
            }
            SubtitleFormat::Vtt => {
                let plain = |text: &str| text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
                let who = if speaker.is_empty() { String::new() } else { format!("<v {}>", plain(speaker)) };
                write!(out, "{} --> {}\n{who}{}\n\n", clock(*from, '.', 3), clock(*to, '.', 3), plain(&text))
            }
            SubtitleFormat::Sbv => {
                let short = |at| clock(at, '.', 3)[1..].to_owned();
                write!(out, "{},{}\n{text}\n\n", short(*from), short(*to))
            }
            SubtitleFormat::Txt => writeln!(out, "{}", text.replace('\n', " ")),
            SubtitleFormat::Csv => {
                write!(out, "{},{},{},{}\r\n", clock(*from, '.', 3), clock(*to, '.', 3), cell(speaker), cell(&text))
            }
            SubtitleFormat::Ass | SubtitleFormat::Ssa => {
                let first = if format == SubtitleFormat::Ass { "0" } else { "Marked=0" };
                // A brace would open a mark, and a comma would end the name.
                let said = text.replace('{', "(").replace('}', ")").replace('\n', "\\N");
                let who = speaker.replace([',', '\n'], " ");
                writeln!(out, "Dialogue: {first},{},{},Default,{who},0,0,0,,{said}", hundredths(*from), hundredths(*to))
            }
            SubtitleFormat::Json => Ok(()),
        };
    }
    out
}

/// The two formats that have a look, with the one that a person chose. The picture has 1080 lines there too.
pub fn styled(cues: &[Shown], format: SubtitleFormat, style: &Style) -> String {
    let style = style.safe();
    let ass = format != SubtitleFormat::Ssa;
    // ASS writes the opacity backwards: 0 is solid.
    let through = |opacity: u8| 255 - u32::from(opacity) * 255 / 100;
    let color = |color: Color, opacity: u8| {
        let [red, green, blue] = color.0;
        if ass {
            format!("&H{:02X}{blue:02X}{green:02X}{red:02X}", through(opacity))
        } else {
            (u32::from(blue) << 16 | u32::from(green) << 8 | u32::from(red)).to_string()
        }
    };
    let line = match style.spot {
        Spot::Bottom => 0,
        Spot::Middle => 1,
        Spot::Top => 2,
    };
    let side = match style.side {
        Side::Left => 1,
        Side::Center => 2,
        Side::Right => 3,
    };
    // ASS counts as a keypad. The old format counts 1 to 3, and adds 4 for the top and 8 for the middle.
    let place = if ass { side + line * 3 } else { side + [0, 8, 4][line] };
    // Its size is of the whole line of letters, and ours is of the letters.
    let size = style.size * 1.18;
    let boxed = style.background.filter(|_| style.background_opacity > 0);
    let (border, outline, shadow) = match boxed {
        // A box takes the place of the outline, and its width is the space around the letters.
        Some(_) => (3, style.size * 0.22, 0.0),
        None => (1, style.outline, f32::from(style.shadow) / 100.0 * style.size * 0.12),
    };
    let edge = boxed.map_or((style.outline_color, style.opacity), |ground| (ground, style.background_opacity));
    let bold = if style.bold { -1 } else { 0 };
    let italic = if style.italic { -1 } else { 0 };
    let (sides, margin) = (style.sides * 19.2, style.margin * 10.8);
    let font = style.font.replace(',', " ");
    let looks = |name: &str, letters: Color| {
        if ass {
            format!(
                "Style: {name},{font},{size:.0},{},{},{},{},{bold},{italic},0,0,100,100,{:.1},0,{border},{outline:.1},{shadow:.1},{place},{sides:.0},{sides:.0},{margin:.0},1\n",
                color(letters, style.opacity),
                color(style.highlight, style.opacity),
                color(edge.0, edge.1),
                color(Color([0, 0, 0]), 60),
                style.spacing / 100.0 * style.size,
            )
        } else {
            format!(
                "Style: {name},{font},{size:.0},{},{},{},0,{bold},{italic},{border},{outline:.0},{shadow:.0},{place},{sides:.0},{sides:.0},{margin:.0},0,1\n",
                color(letters, 100),
                color(style.highlight, 100),
                color(edge.0, 100),
            )
        }
    };
    let whole = head(format);
    let start = whole.find("Style: ").unwrap_or(whole.len());
    let end = whole[start..].find('\n').map_or(whole.len(), |at| start + at + 1);
    let mut out = whole[..start].to_owned() + &looks("Default", style.color);
    let mut tones: Vec<u8> =
        if style.by_speaker { cues.iter().filter_map(|cue| cue.tone).collect() } else { Vec::new() };
    tones.sort_unstable();
    tones.dedup();
    for tone in &tones {
        out += &looks(&format!("Speaker{tone}"), style.color_of(Some(*tone)));
    }
    out += &whole[end..];
    let clean = |text: &str| text.trim().replace('{', "(").replace('}', ")").replace('\n', "\\N");
    let entrance = |lasts: u64| {
        let time = u64::from(style.entrance).min(lasts);
        match style.animation {
            _ if !ass || time == 0 => String::new(),
            Animation::None => String::new(),
            // Going up needs the place of each line, that only who draws knows. The rest of the entrance is the same.
            Animation::Fade | Animation::Rise => format!("{{\\fad({time},0)}}"),
            Animation::Pop => format!("{{\\fad({time},0)\\fscx70\\fscy70\\t(0,{time},\\fscx100\\fscy100)}}"),
        }
    };
    for cue in cues {
        let name =
            cue.tone.filter(|tone| tones.contains(tone)).map_or("Default".to_owned(), |tone| format!("Speaker{tone}"));
        let who = cue.speaker.replace([',', '\n'], " ");
        let first = if ass { "0" } else { "Marked=0" };
        let beside = cue.beside.as_deref().map(|text| {
            let small = if ass { "{\\fscx78\\fscy78}" } else { "" };
            format!("\\N{small}{}", clean(text))
        });
        let mut say = |from: u64, to: u64, text: &str| {
            if to > from {
                let (from, to) = (hundredths(from), hundredths(to));
                let beside = beside.as_deref().unwrap_or_default();
                let _ = writeln!(out, "Dialogue: {first},{from},{to},{name},{who},0,0,0,,{text}{beside}");
            }
        };
        if style.mode == Mode::Sentence || !ass || cue.words.is_empty() {
            say(cue.from, cue.to, &(entrance(cue.to - cue.from) + &clean(&cue.text)));
            continue;
        }
        // One event for each word, so the picture is the one of the preview in every player that reads the format.
        let mut from = cue.from;
        let mut at = 0;
        for (index, (word, start, _)) in cue.words.iter().enumerate() {
            let until = cue.words.get(index + 1).map_or(cue.to, |next| next.1).min(cue.to);
            let text = if style.mode == Mode::Word {
                from = (*start).max(cue.from);
                entrance(until.saturating_sub(from)) + &clean(word)
            } else {
                let Some(found) = cue.text[at..].find(word.trim()).map(|found| found + at) else { continue };
                at = found + word.trim().len();
                let (before, after) = (&cue.text[..found], &cue.text[at..]);
                let lit = color(style.highlight, style.opacity);
                let back = color(style.color_of(cue.tone), style.opacity);
                let lines = |text: &str| text.replace('{', "(").replace('}', ")").replace('\n', "\\N");
                let enter = if index == 0 { entrance(until.saturating_sub(from)) } else { String::new() };
                format!("{enter}{}{{\\1c{lit}&}}{}{{\\1c{back}&}}{}", lines(before), lines(word.trim()), lines(after))
            };
            say(from, until, &text);
            from = until;
        }
    }
    out
}

fn head(format: SubtitleFormat) -> String {
    let (version, styles, rest) = if format == SubtitleFormat::Ass {
        (
            "v4.00+",
            "[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Arial,54,&H00FFFFFF,&H00FFFFFF,&H00000000,&H80000000,0,0,0,0,100,100,0,0,1,3,0,2,60,60,50,1",
            "Layer",
        )
    } else {
        (
            "v4.00",
            "[V4 Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, TertiaryColour, BackColour, Bold, Italic, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, AlphaLevel, Encoding\nStyle: Default,Arial,54,16777215,16777215,0,0,0,0,1,3,0,2,60,60,50,0,1",
            "Marked",
        )
    };
    format!(
        "[Script Info]\nScriptType: {version}\nPlayResX: 1920\nPlayResY: 1080\nWrapStyle: 2\n\n{styles}\n\n[Events]\nFormat: {rest}, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read;

    #[test]
    fn what_is_written_is_read_again_the_same() {
        let cue = |from, to, text: &str, speaker: &str| Cue { from, to, text: text.into(), speaker: speaker.into() };
        let cues = [
            cue(0, 1_230, "Ninguém <queria> assinar & pronto.", "Marina Dias"),
            cue(1_230, 4_000, "=SUM(A1)\n\"disse\", ele; sim", "Tomás"),
            cue(3_600_000 + 5_120, 3_600_000 + 9_990, "河流不会等城市做决定。\nالنهر لا ينتظر", ""),
        ];
        for format in SubtitleFormat::ALL {
            if format == SubtitleFormat::Txt {
                continue;
            }
            let opened = read(write(&cues, format).as_bytes()).unwrap();
            assert_eq!((opened.format, opened.skipped), (format, 0));
            let speaks = !matches!(format, SubtitleFormat::Srt | SubtitleFormat::Sbv);
            for (one, wanted) in opened.cues.iter().zip(&cues) {
                assert_eq!((one.from, one.to, &one.text), (wanted.from, wanted.to, &wanted.text), "{format:?}");
                assert_eq!(one.speaker, if speaks { wanted.speaker.as_str() } else { "" }, "{format:?}");
            }
            assert_eq!(opened.cues.len(), 3);
        }
        assert_eq!(write(&cues[2..], SubtitleFormat::Txt), "河流不会等城市做决定。 النهر لا ينتظر\n");
    }

    #[test]
    fn the_look_goes_in_the_file_and_the_text_is_read_again() {
        let words = [("Então", 0, 300), ("a", 300, 400), ("água", 400, 900)];
        let cue = Shown {
            from: 0,
            to: 1_500,
            text: "Então\na água".into(),
            words: words.map(|(word, from, to)| (word.into(), from, to)).to_vec(),
            speaker: "Tomás".into(),
            tone: Some(2),
            beside: None,
        };
        let second =
            Shown { from: 2_000, to: 3_000, words: Vec::new(), beside: Some("So the water".into()), ..cue.clone() };
        for (name, style) in Style::ready() {
            for format in [SubtitleFormat::Ass, SubtitleFormat::Ssa] {
                let text = styled(&[cue.clone(), second.clone()], format, &style);
                let opened = read(text.as_bytes()).unwrap();
                assert_eq!((opened.format, opened.skipped), (format, 0), "{name}");
                let last = opened.cues.last().unwrap();
                assert_eq!(
                    (last.from, last.to, last.text.as_str()),
                    (2_000, 3_000, "Então\na água\nSo the water"),
                    "{name}"
                );
            }
        }
        let ready = Style::ready();
        let lit = styled(std::slice::from_ref(&cue), SubtitleFormat::Ass, &ready[3].1);
        assert_eq!(lit.matches("Dialogue:").count(), 3, "one for each word: {lit}");
        assert!(lit.contains("Então\\Na {\\1c&H002D45F2&}água{\\1c&H00FFFFFF&}"), "{lit}");
        let speaker = styled(std::slice::from_ref(&cue), SubtitleFormat::Ass, &ready[4].1);
        assert!(speaker.contains("Style: Speaker2,Archivo,") && speaker.contains(",Speaker2,Tomás,"), "{speaker}");
    }

    #[test]
    fn times_are_written_as_each_format_asks() {
        assert_eq!((hundredths(61_004), hundredths(3_600_000)), ("0:01:01.00".into(), "1:00:00.00".into()));
        assert!(
            write(&[Cue { from: 1, to: 2, ..Cue::default() }], SubtitleFormat::Sbv)
                .starts_with("0:00:00.001,0:00:00.002\n")
        );
    }
}
