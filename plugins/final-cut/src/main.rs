//! A text as captions and markers of Final Cut Pro, in FCPXML 1.11.

mod kit;

use std::fmt::Write as _;

use serde_json::{Value, json};

fn safe(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The frame where a moment falls, as a fraction of a second. Final Cut refuses what is between two frames.
fn time(milliseconds: u64, (frames, seconds): (u64, u64)) -> String {
    let frame = (milliseconds * frames + 500 * seconds) / (1_000 * seconds);
    if frame == 0 { "0s".into() } else { format!("{}/{frames}s", frame * seconds) }
}

fn main() {
    let ask = kit::hear();
    let text = |name: &str| safe(ask[name].as_str().unwrap_or_default());
    let number = |value: &Value| value.as_u64().filter(|value| *value > 0);
    let rate = number(&ask["rate"][0]).zip(number(&ask["rate"][1])).unwrap_or((25, 1));
    let lines: Vec<_> = ask["lines"].as_array().into_iter().flatten().collect();
    let last = lines.iter().filter_map(|line| line["to"].as_u64()).max().unwrap_or(1_000);
    let whole = time(ask["length"].as_u64().unwrap_or(0).max(last), rate);
    let language = ask["language"].as_str().unwrap_or("en");
    let mut inside = String::new();
    for (at, line) in lines.iter().enumerate() {
        let (from, to) = (line["from"].as_u64().unwrap_or(0), line["to"].as_u64().unwrap_or(0));
        let said = safe(line["text"].as_str().unwrap_or_default());
        let who = safe(line["speaker"].as_str().unwrap_or_default());
        let (start, length) = (time(from, rate), time(to.saturating_sub(from).max(100), rate));
        let _ = write!(
            inside,
            "<caption lane=\"1\" offset=\"{start}\" name=\"{said}\" duration=\"{length}\" role=\"iTT?captionFormat=ITT.{language}\"><text placement=\"bottom\"><text-style ref=\"ts{at}\">{said}</text-style></text><text-style-def id=\"ts{at}\"><text-style font=\".AppleSystemUIFont\" fontSize=\"13\" fontColor=\"1 1 1 1\"/></text-style-def></caption>"
        );
        // A marker where someone else starts to speak.
        let before = at.checked_sub(1).and_then(|at| lines[at]["speaker"].as_str()).unwrap_or_default();
        if !who.is_empty() && line["speaker"].as_str() != Some(before) {
            let _ = write!(
                inside,
                "<marker start=\"{start}\" duration=\"{}\" value=\"{who}\"/>",
                time(1_000 * rate.1 / rate.0 + 1, rate)
            );
        }
    }
    let (name, project) = (text("name"), text("project"));
    let frame = format!("{}/{}s", rate.1, rate.0);
    let file = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE fcpxml>\n<fcpxml version=\"1.11\"><resources><format id=\"r1\" frameDuration=\"{frame}\" width=\"1920\" height=\"1080\"/></resources><library><event name=\"{project}\"><project name=\"{name}\"><sequence format=\"r1\" duration=\"{whole}\"><spine><gap name=\"Gap\" offset=\"0s\" start=\"0s\" duration=\"{whole}\">{inside}</gap></spine></sequence></project></event></library></fcpxml>\n"
    );
    kit::done(json!({ "files": [{ "name": ask["name"].as_str().unwrap_or("text"), "text": file }] }));
}
