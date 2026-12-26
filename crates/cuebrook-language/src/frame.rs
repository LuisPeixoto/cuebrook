use serde::{Deserialize, Serialize};

use crate::Part;

/// How a model marks who speaks. These marks are the only thing in a request that the model reads as an order of the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Family {
    /// Hy-MT, made to translate.
    Hy,
    Gemma,
    /// Qwen and most of the others.
    ChatMl,
    /// MADLAD-400: a text goes in and its translation comes out. It has no conversation.
    Madlad,
}

impl Family {
    /// A request, with what the app asks, and the start of the answer when part of it is known.
    pub fn ask(self, text: &str, answer: &str) -> Vec<Part> {
        let (before, after) = match self {
            Self::Hy => ("<｜hy_User｜>", "<｜hy_Assistant｜>"),
            Self::Gemma => ("<|turn>user\n", "<turn|>\n<|turn>model\n"),
            Self::ChatMl => ("<|im_start|>user\n", "<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n"),
            Self::Madlad => ("", ""),
        };
        let mut parts = vec![Part::mark(before), Part::text(text), Part::mark(after)];
        if !answer.is_empty() {
            parts.push(Part::text(answer));
        }
        parts
    }
}
