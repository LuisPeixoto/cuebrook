//! Answers what the app asks about a text: summaries, reviews and names. The question says the form of the answer.

mod kit;

use serde_json::json;

fn main() {
    // { "do": "answer", "text": "…", "most": tokens }
    let ask = kit::hear();
    let question = ask["text"].as_str().unwrap_or_default();
    // With the need of the internet and a key, this is where a service is asked:
    // let answer = kit::fetch("POST", "https://api.example.com/v1/chat", &[("authorization", "Bearer {key}")], &body);
    kit::done(json!({ "text": format!("{} letters were asked.", question.chars().count()) }));
}
