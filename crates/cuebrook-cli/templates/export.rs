//! Makes one file from the lines of a text.

mod kit;

use std::fmt::Write as _;

use serde_json::json;

fn main() {
    // { "do": "export", "format", "project", "name", "language", "length", "rate", "lines": [{ "from", "to", "speaker", "text", "beside" }] }
    let ask = kit::hear();
    let mut out = String::new();
    for line in ask["lines"].as_array().into_iter().flatten() {
        // Times are whole numbers of milliseconds.
        let seconds = line["from"].as_u64().unwrap_or(0) / 1_000;
        let _ = writeln!(out, "{seconds}\t{}", line["text"].as_str().unwrap_or_default());
    }
    let name = ask["name"].as_str().unwrap_or("text");
    kit::done(json!({ "files": [{ "name": name, "text": out }] }));
}
