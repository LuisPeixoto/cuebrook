//! Translates lines. A line that it does not know is null, and is left for another engine or for a person.

mod kit;

use serde_json::{Value, json};

fn main() {
    // { "do": "translate", "from", "to", "lines": ["…"], "terms": [{ "from", "to" }] }
    let ask = kit::hear();
    let lines: Vec<Value> = ask["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|line| match line.as_str() {
            Some("Good morning.") if ask["to"] == "pt-BR" => json!("Bom dia."),
            _ => Value::Null,
        })
        .collect();
    kit::done(json!({ "lines": lines }));
}
