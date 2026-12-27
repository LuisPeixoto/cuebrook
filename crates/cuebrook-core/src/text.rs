use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{GlossaryId, ProjectId, SegmentId, SpeakerId, TermId, Word};

/// Who wrote a text the last time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Machine,
    Person,
    Imported,
}

/// A stretch of text that people read and change. What the engine heard stays apart, as it was.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    pub id: SegmentId,
    pub from: u64,
    pub to: u64,
    pub text: String,
    /// The time of each word, while the text is the one that was heard.
    #[serde(default)]
    pub words: Vec<Word>,
    /// What this one translates.
    #[serde(default)]
    pub source: Option<SegmentId>,
    /// The text it was made from. When the source says something else now, the translation is outdated.
    #[serde(default)]
    pub source_text: Option<String>,
    #[serde(default)]
    pub speaker: Option<SpeakerId>,
    #[serde(default)]
    pub reviewed: bool,
    /// No machine writes over it.
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub note: String,
    /// Only when it is not the one of the whole text.
    #[serde(default)]
    pub language: Option<String>,
    /// A new paragraph starts here.
    #[serde(default)]
    pub paragraph: bool,
    pub origin: Origin,
}

impl Segment {
    pub fn new(from: u64, to: u64, text: &str, origin: Origin) -> Self {
        Self {
            id: SegmentId::new(),
            from,
            to,
            text: text.trim().to_owned(),
            words: Vec::new(),
            source: None,
            source_text: None,
            speaker: None,
            reviewed: false,
            locked: false,
            favorite: false,
            note: String::new(),
            language: None,
            paragraph: false,
            origin,
        }
    }
}

/// What someone does in a recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Interviewer,
    Interviewee,
    Host,
    Narrator,
    Guest,
    Participant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Speaker {
    pub id: SpeakerId,
    pub name: String,
    pub role: Role,
    /// From one to eight, in the palette of the interface.
    pub tone: u8,
}

/// What to do with a term of a glossary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rule {
    /// Write what the glossary says in each language.
    Translate,
    /// Leave it as it is, in every language.
    Keep,
    /// The right spelling, in the transcript and in the translations.
    Prefer,
}

/// What a term is. It only helps to find it, and never changes how it is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Place,
    Official,
    Organisation,
    Party,
    Institution,
    Military,
    Diplomacy,
    Acronym,
    Economy,
    /// Any other name of a person or of a thing.
    Name,
    Other,
}

/// The office of someone. Offices change, so each one says since when, when it was checked and where.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Office {
    /// By language.
    #[serde(default)]
    pub title: BTreeMap<String, String>,
    /// Days, as `2026-12-27`. Empty is not known.
    #[serde(default)]
    pub since: String,
    #[serde(default)]
    pub checked: String,
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Term {
    pub id: TermId,
    pub text: String,
    pub rule: Rule,
    /// By language. For `Prefer`, the spellings that are wrong are in `wrong`.
    #[serde(default)]
    pub translations: BTreeMap<String, String>,
    #[serde(default)]
    pub wrong: Vec<String>,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub category: Option<Category>,
    #[serde(default)]
    pub office: Option<Office>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Glossary {
    pub id: GlossaryId,
    pub name: String,
    /// The projects that use it. Empty is every project.
    pub projects: Vec<ProjectId>,
    pub terms: Vec<Term>,
}

/// `pt-BR` is `pt`: what the models that do not tell countries apart understand.
pub fn base_language(code: &str) -> &str {
    code.split(['-', '_']).next().unwrap_or(code)
}

/// The name of a language in English, that is how the models are asked. The interface has its own names.
pub fn language_name(code: &str) -> Option<&'static str> {
    let exact = match code {
        "pt-BR" => Some("Brazilian Portuguese"),
        "pt-PT" => Some("European Portuguese"),
        "es-419" => Some("Latin American Spanish"),
        "zh-Hant" | "zh-TW" => Some("Traditional Chinese"),
        "zh-Hans" | "zh-CN" => Some("Simplified Chinese"),
        "en-GB" => Some("British English"),
        "fr-CA" => Some("Canadian French"),
        _ => None,
    };
    exact.or(match base_language(code) {
        "af" => Some("Afrikaans"),
        "am" => Some("Amharic"),
        "ar" => Some("Arabic"),
        "az" => Some("Azerbaijani"),
        "be" => Some("Belarusian"),
        "bg" => Some("Bulgarian"),
        "bn" => Some("Bengali"),
        "bs" => Some("Bosnian"),
        "ca" => Some("Catalan"),
        "cs" => Some("Czech"),
        "cy" => Some("Welsh"),
        "da" => Some("Danish"),
        "de" => Some("German"),
        "el" => Some("Greek"),
        "en" => Some("English"),
        "es" => Some("Spanish"),
        "et" => Some("Estonian"),
        "eu" => Some("Basque"),
        "fa" => Some("Persian"),
        "fi" => Some("Finnish"),
        "fr" => Some("French"),
        "gl" => Some("Galician"),
        "gu" => Some("Gujarati"),
        "he" => Some("Hebrew"),
        "hi" => Some("Hindi"),
        "hr" => Some("Croatian"),
        "ht" => Some("Haitian Creole"),
        "hu" => Some("Hungarian"),
        "hy" => Some("Armenian"),
        "id" => Some("Indonesian"),
        "is" => Some("Icelandic"),
        "it" => Some("Italian"),
        "ja" => Some("Japanese"),
        "ka" => Some("Georgian"),
        "kk" => Some("Kazakh"),
        "km" => Some("Khmer"),
        "kn" => Some("Kannada"),
        "ko" => Some("Korean"),
        "lo" => Some("Lao"),
        "lt" => Some("Lithuanian"),
        "lv" => Some("Latvian"),
        "mk" => Some("Macedonian"),
        "ml" => Some("Malayalam"),
        "mn" => Some("Mongolian"),
        "mr" => Some("Marathi"),
        "ms" => Some("Malay"),
        "my" => Some("Burmese"),
        "ne" => Some("Nepali"),
        "nl" => Some("Dutch"),
        "no" | "nb" | "nn" => Some("Norwegian"),
        "pa" => Some("Punjabi"),
        "pl" => Some("Polish"),
        "ps" => Some("Pashto"),
        "pt" => Some("Portuguese"),
        "ro" => Some("Romanian"),
        "ru" => Some("Russian"),
        "si" => Some("Sinhala"),
        "sk" => Some("Slovak"),
        "sl" => Some("Slovenian"),
        "so" => Some("Somali"),
        "sq" => Some("Albanian"),
        "sr" => Some("Serbian"),
        "sv" => Some("Swedish"),
        "sw" => Some("Swahili"),
        "ta" => Some("Tamil"),
        "te" => Some("Telugu"),
        "tg" => Some("Tajik"),
        "th" => Some("Thai"),
        "tl" => Some("Filipino"),
        "tr" => Some("Turkish"),
        "uk" => Some("Ukrainian"),
        "ur" => Some("Urdu"),
        "uz" => Some("Uzbek"),
        "vi" => Some("Vietnamese"),
        "yo" => Some("Yoruba"),
        "zh" => Some("Chinese"),
        "zu" => Some("Zulu"),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_country_changes_the_name_and_an_unknown_language_has_none() {
        for (code, name) in [
            ("pt-BR", Some("Brazilian Portuguese")),
            ("pt-PT", Some("European Portuguese")),
            ("pt", Some("Portuguese")),
        ] {
            assert_eq!(language_name(code), name);
        }
        assert_eq!(
            (language_name("de-AT"), language_name("xx"), base_language("zh-Hant")),
            (Some("German"), None, "zh")
        );
    }
}
