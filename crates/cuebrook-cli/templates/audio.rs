//! Changes a sound. It comes in pieces of some seconds, as numbers of 32 bits with a point, one after the other for each channel, in base64.
//! As much has to go back as came, so no moment changes its place.

mod kit;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::json;

fn main() {
    // { "do": "audio", "rate", "channels", "length" }
    kit::hear();
    while let Some(piece) = kit::more() {
        let mut bytes = STANDARD.decode(piece["audio"].as_str().unwrap_or_default()).expect("base64");
        for number in bytes.chunks_exact_mut(4) {
            let sample = f32::from_le_bytes([number[0], number[1], number[2], number[3]]);
            // Half of the volume.
            number.copy_from_slice(&(sample * 0.5).to_le_bytes());
        }
        kit::part(json!({ "audio": STANDARD.encode(bytes) }));
    }
    kit::done(json!({}));
}
