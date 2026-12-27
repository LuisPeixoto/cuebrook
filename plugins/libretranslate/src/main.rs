//! Translates with LibreTranslate. The app asks for it, and puts the key where it says `{key}`.

mod kit;

use serde_json::{Value, json};

/// Its codes have no country.
fn code(language: &str) -> &str {
    match language {
        "zh-Hant" => "zt",
        other => other.split('-').next().unwrap_or(other),
    }
}

fn main() {
    let ask = kit::hear();
    let body = json!({
        "q": ask["lines"], "source": ask["from"].as_str().map_or("auto", code), "target": ask["to"].as_str().map_or("en", code), "format": "text",
    });
    let headers = [("content-type", "application/json"), ("authorization", "Bearer {key}")];
    let answer = kit::fetch("POST", "https://libretranslate.com/translate", &headers, &body.to_string());
    let said: Value = answer["body"].as_str().and_then(|text| serde_json::from_str(text).ok()).unwrap_or_default();
    match said["translatedText"].as_array() {
        Some(lines) if answer["status"] == 200 => kit::done(json!({ "lines": lines })),
        _ => {
            // The text of the service, and never the one of the person.
            let why = said["error"].as_str().or(answer["error"].as_str()).unwrap_or("the service did not answer");
            kit::say(json!({ "error": why }));
        }
    }
}
