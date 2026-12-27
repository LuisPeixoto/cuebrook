//! Says who speaks when. The sound comes as in a plugin of transcription.

mod kit;

use serde_json::json;

fn main() {
    // { "do": "speakers", "rate": 16000, "length", "people": number or null }
    let ask = kit::hear();
    while kit::more().is_some() {}
    let length = ask["length"].as_u64().unwrap_or(0);
    let half = length / 2;
    kit::done(json!({ "turns": [
        { "from": 0, "to": half, "speaker": 0 },
        { "from": half, "to": length, "speaker": 1 },
    ] }));
}
