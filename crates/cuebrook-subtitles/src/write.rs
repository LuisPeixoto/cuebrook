use std::fmt::Write as _;

use serde_json::json;

use crate::{Cue, SubtitleFormat};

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
    fn times_are_written_as_each_format_asks() {
        assert_eq!((hundredths(61_004), hundredths(3_600_000)), ("0:01:01.00".into(), "1:00:00.00".into()));
        assert!(
            write(&[Cue { from: 1, to: 2, ..Cue::default() }], SubtitleFormat::Sbv)
                .starts_with("0:00:00.001,0:00:00.002\n")
        );
    }
}
