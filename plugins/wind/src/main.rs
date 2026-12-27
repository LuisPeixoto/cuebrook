//! Takes away what is below 90 Hz, where the wind is and the voice is not: two filters of Butterworth of second order, one after the other.

mod kit;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::json;

const EDGE: f64 = 90.0;

#[derive(Clone, Copy, Default)]
struct Memory([f64; 4]);

fn main() {
    let ask = kit::hear();
    let rate = ask["rate"].as_f64().unwrap_or(48_000.0);
    let channels = usize::try_from(ask["channels"].as_u64().unwrap_or(1)).unwrap_or(1).max(1);
    // The numbers of a filter that lets the high ones pass, as in the cookbook of Robert Bristow-Johnson.
    let turn = std::f64::consts::TAU * EDGE / rate;
    let (cosine, slope) = (turn.cos(), turn.sin() / std::f64::consts::SQRT_2);
    let whole = 1.0 + slope;
    let (side, middle) = ((1.0 + cosine) / 2.0 / whole, -(1.0 + cosine) / whole);
    let (first, second) = (-2.0 * cosine / whole, (1.0 - slope) / whole);
    let mut kept = vec![[Memory::default(); 2]; channels];
    while let Some(piece) = kit::more() {
        let mut bytes = STANDARD.decode(piece["audio"].as_str().unwrap_or_default()).expect("base64");
        for (at, number) in bytes.chunks_exact_mut(4).enumerate() {
            let mut value = f64::from(f32::from_le_bytes([number[0], number[1], number[2], number[3]]));
            for Memory([x1, x2, y1, y2]) in &mut kept[at % channels] {
                let out = side * value + middle * *x1 + side * *x2 - first * *y1 - second * *y2;
                (*x2, *x1, *y2, *y1) = (*x1, value, *y1, out);
                value = out;
            }
            number.copy_from_slice(&(value as f32).to_le_bytes());
        }
        kit::part(json!({ "audio": STANDARD.encode(bytes) }));
    }
    kit::done(json!({}));
}
