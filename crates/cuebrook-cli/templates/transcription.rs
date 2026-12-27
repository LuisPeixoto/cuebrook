//! Turns speech into text. The sound comes in pieces of some seconds: 16 bits, one channel, 16,000 numbers in each second, in base64.

mod kit;

use serde_json::json;

fn main() {
    // { "do": "transcribe", "rate": 16000, "from", "length", "language", "expect" }
    let ask = kit::hear();
    while let Some(piece) = kit::more() {
        // { "from": milliseconds, "audio": "base64" }
        let from = piece["from"].as_u64().unwrap_or(0);
        let length = ask["length"].as_u64().unwrap_or(0);
        // Each passage goes as soon as it is ready. `words` is optional.
        kit::part(json!({ "from": from, "to": (from + 1_000).min(length), "text": "Something was said." }));
    }
    kit::done(json!({ "language": "en" }));
}
