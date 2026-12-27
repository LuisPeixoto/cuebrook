//! The conversation with Cuebrook. Each line is a JSON object. This file is yours: change it as you want.

use std::io::{BufRead, Write};

use serde_json::{Value, json};

/// The next line of the app.
pub fn hear() -> Value {
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).expect("the app left");
    serde_json::from_str(&line).expect("a line of JSON")
}

pub fn say(line: Value) {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{line}").expect("the app left");
    out.flush().expect("the app left");
}

/// The next piece of what the app has to give, such as sound. None when there is no more.
#[allow(dead_code)]
pub fn more() -> Option<Value> {
    say(json!({ "more": {} }));
    Some(hear()).filter(|piece| piece["end"] != json!(true))
}

/// A piece of the answer.
#[allow(dead_code)]
pub fn part(piece: Value) {
    say(json!({ "part": piece }));
}

/// Asks a service. The address has to be in `hosts`, and `{key}` in a header is where the app puts the key of the person.
#[allow(dead_code)]
pub fn fetch(method: &str, url: &str, headers: &[(&str, &str)], body: &str) -> Value {
    say(json!({ "fetch": { "method": method, "url": url, "headers": headers, "body": body } }));
    hear()
}

/// The answer. The plugin ends after it.
pub fn done(answer: Value) {
    say(json!({ "done": answer }));
}
