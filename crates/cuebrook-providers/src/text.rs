use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};

use cuebrook_core::base_language;
use cuebrook_language::{EngineError, Job, Question, Result, Thinker, Tone, Translator, blocks, read_lines, request};
use cuebrook_network::Purpose;
use serde_json::{Value, json};

use crate::{Provider, Service};

const JSON: &str = "application/json";
/// Texts in one request, for the services that take a list.
const LIST: usize = 40;

impl Translator for Provider {
    fn external(&self) -> bool {
        true
    }

    fn translate(&self, job: &Job, cancel: &AtomicBool, hear: &mut dyn FnMut(usize, String)) -> Result<()> {
        match self.service {
            Service::OpenAi | Service::Compatible => self.by_lines(job, cancel, hear),
            Service::DeepL | Service::Google => self.by_list(job, cancel, hear),
            Service::Deepgram | Service::AssemblyAi => Err(EngineError::Refused),
        }
    }
}

impl Thinker for Provider {
    fn external(&self) -> bool {
        true
    }

    fn think(&self, questions: &[Question], cancel: &AtomicBool, hear: &mut dyn FnMut(usize, String)) -> Result<()> {
        if !self.service.writes() {
            return Err(EngineError::Refused);
        }
        for (at, one) in questions.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Err(EngineError::Cancelled);
            }
            // It follows no grammar, so who reads the answer leaves out what has not the form that was asked.
            hear(at, self.write(&one.text, one.most, cancel)?);
        }
        Ok(())
    }
}

impl Provider {
    /// Asks a model of language for a text.
    pub fn write(&self, text: &str, most: usize, cancel: &AtomicBool) -> Result<String> {
        let mut body = json!({ "model": self.model, "messages": [{ "role": "user", "content": text }] });
        if self.service == Service::OpenAi {
            // Most of what is asked here needs no long thinking, and the thinking is paid too.
            body["reasoning_effort"] = json!("low");
            body["max_completion_tokens"] = json!(most + 2_000);
            body["store"] = json!(false);
        } else {
            body["max_tokens"] = json!(most);
            body["temperature"] = json!(0);
        }
        let url = self.url("/chat/completions");
        let answer = self.insist("POST", &url, JSON, body.to_string().as_bytes(), Purpose::Text, cancel)?;
        let text = answer["choices"][0]["message"]["content"].as_str();
        text.map(str::to_owned).ok_or(EngineError::Unexpected("an answer without text"))
    }

    fn by_lines(&self, job: &Job, cancel: &AtomicBool, hear: &mut dyn FnMut(usize, String)) -> Result<()> {
        let mut job = job.clone();
        job.done.resize(job.lines.len(), None);
        let mut tried = BTreeSet::new();
        // The blocks are made again after each answer: the next one starts from what this one said, and what it left out is asked again.
        while let Some(block) = blocks(&job).into_iter().find(|block| !tried.contains(&block.asked.start)) {
            if cancel.load(Ordering::Relaxed) {
                return Err(EngineError::Cancelled);
            }
            let asked = request(&job, &block, None);
            let mut text = asked.text;
            if !asked.answer.is_empty() {
                text += &format!(
                    "\nThese lines are already translated. Do not repeat them, and go on from them:\n{}",
                    asked.answer
                );
            }
            let letters: usize = job.lines[block.shown.clone()].iter().map(String::len).sum();
            let found = read_lines(&self.write(&text, letters + 200, cancel)?, &block);
            // A second turn that brings nothing new is the last one for this block.
            if found.is_empty() {
                tried.insert(block.asked.start);
            }
            for (at, line) in found {
                job.done[at] = Some(line.clone());
                hear(at, line);
            }
        }
        Ok(())
    }

    fn by_list(&self, job: &Job, cancel: &AtomicBool, hear: &mut dyn FnMut(usize, String)) -> Result<()> {
        let missing: Vec<_> = (0..job.lines.len()).filter(|at| job.done.get(*at).is_none_or(Option::is_none)).collect();
        for group in missing.chunks(LIST) {
            if cancel.load(Ordering::Relaxed) {
                return Err(EngineError::Cancelled);
            }
            let texts: Vec<_> = group.iter().map(|at| job.lines[*at].as_str()).collect();
            let around = group[0].saturating_sub(5)..(group[group.len() - 1] + 6).min(job.lines.len());
            let answer = if self.service == Service::DeepL {
                self.deepl(job, &texts, &job.lines[around].join(" "), cancel)?
            } else {
                self.google_text(job, &texts, cancel)?
            };
            if answer.len() != group.len() {
                return Err(EngineError::Unexpected("another number of texts"));
            }
            for (at, text) in group.iter().zip(answer) {
                hear(*at, text);
            }
        }
        Ok(())
    }

    fn deepl(&self, job: &Job, texts: &[&str], context: &str, cancel: &AtomicBool) -> Result<Vec<String>> {
        let target = match job.to.as_str() {
            "en" => "EN-US".to_owned(),
            "pt" => "PT-BR".to_owned(),
            other => other.to_uppercase(),
        };
        let mut body = json!({ "text": texts, "target_lang": target, "context": context, "split_sentences": "0" });
        if let Some(from) = &job.from {
            body["source_lang"] = json!(base_language(from).to_uppercase());
        }
        match job.tone {
            Tone::Formal | Tone::Technical => body["formality"] = json!("prefer_more"),
            Tone::Informal => body["formality"] = json!("prefer_less"),
            Tone::Natural => {}
        }
        let url = self.url("/v2/translate");
        let answer = self.insist("POST", &url, JSON, body.to_string().as_bytes(), Purpose::Text, cancel)?;
        Ok(texts_of(&answer["translations"], "text"))
    }

    fn google_text(&self, job: &Job, texts: &[&str], cancel: &AtomicBool) -> Result<Vec<String>> {
        let target = match job.to.as_str() {
            // This one is the Brazilian. The other has its name whole.
            "pt-BR" => "pt",
            "pt-PT" => "pt-PT",
            "zh-Hant" => "zh-TW",
            "zh-Hans" => "zh-CN",
            other => base_language(other),
        };
        let mut body = json!({ "q": texts, "target": target, "format": "text" });
        if let Some(from) = &job.from {
            body["source"] = json!(base_language(from));
        }
        let base = self.address.as_deref().unwrap_or("https://translation.googleapis.com");
        let url = format!("{base}/language/translate/v2");
        let answer = self.insist("POST", &url, JSON, body.to_string().as_bytes(), Purpose::Text, cancel)?;
        Ok(texts_of(&answer["data"]["translations"], "translatedText"))
    }
}

fn texts_of(list: &Value, name: &str) -> Vec<String> {
    let list = list.as_array().map_or(&[][..], Vec::as_slice);
    list.iter().map(|one| one[name].as_str().unwrap_or_default().trim().to_owned()).collect()
}
