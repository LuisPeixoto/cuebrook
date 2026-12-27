use serde::{Deserialize, Serialize};

/// What makes a subtitle easy to read. Each language starts from its own habit, and a person changes what they want.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Rules {
    /// Letters in a line. A wide letter, such as the ones of Chinese, counts as two.
    pub line: usize,
    pub lines: usize,
    /// Letters in a second.
    pub speed: usize,
    pub shortest: u64,
    pub longest: u64,
    /// Between two subtitles, so the eye sees that one left.
    pub gap: u64,
    pub split: bool,
    pub meaning: bool,
    pub pauses: bool,
    pub overlaps: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            line: 42,
            lines: 2,
            speed: 17,
            shortest: 1_000,
            longest: 7_000,
            gap: 80,
            split: true,
            meaning: true,
            pauses: true,
            overlaps: true,
        }
    }
}

fn base(language: &str) -> &str {
    language.split(['-', '_']).next().unwrap_or(language)
}

/// Written without spaces between the words.
pub(crate) fn has_no_spaces(language: &str) -> bool {
    matches!(base(language), "zh" | "ja" | "th" | "lo" | "km" | "my" | "yue")
}

impl Rules {
    pub fn of(language: &str) -> Self {
        let (line, speed) = match base(language) {
            "zh" | "ja" | "yue" => (32, 9),
            "ko" => (32, 12),
            "th" | "lo" | "km" | "my" => (35, 17),
            _ => (42, 17),
        };
        Self { line, speed, ..Self::default() }
    }

    /// The same rules, with nothing that would never end or never fit.
    #[must_use]
    pub fn safe(&self) -> Self {
        let shortest = self.shortest.clamp(300, 5_000);
        Self {
            line: self.line.clamp(10, 100),
            lines: self.lines.clamp(1, 4),
            speed: self.speed.clamp(5, 60),
            shortest,
            longest: self.longest.clamp(shortest + 500, 20_000),
            gap: self.gap.min(1_000),
            ..self.clone()
        }
    }
}

/// Words that lean on the next one. A line that ends with one of them makes the eye wait.
pub(crate) fn leans(language: &str, word: &str) -> bool {
    let list = match base(language) {
        "pt" => {
            "o a os as um uma uns umas de do da dos das em no na nos nas num numa por pelo pela pelos pelas para pra pro com sem sob sobre \
             entre até ao à aos às e ou mas que se não nem meu minha meus minhas seu sua seus suas nosso nossa nossos nossas este esta \
             estes estas esse essa esses essas aquele aquela dr dra sr sra dom dona são santa muito tão mais"
        }
        "en" => {
            "the a an of to in on at by for with from into and or but nor not no my your his her its our their this that these those \
             is are was were be been has have had will would can could should may might must do does did mr mrs ms dr st very so too as if"
        }
        "es" => {
            "el la los las lo un una unos unas de del al a en con sin por para sobre entre hasta y e o u ni que si no mi mis tu tus su sus \
             nuestro nuestra nuestros nuestras este esta estos estas ese esa esos esas aquel aquella sr sra dr dra don doña muy tan más se me te le"
        }
        "fr" => {
            "le la les l' un une des de du d' à au aux en dans par pour sur sous avec sans et ou ni que qu' si ne n' mon ma mes ton ta tes \
             son sa ses notre nos votre vos leur leurs ce cet cette ces m. mme dr je tu il elle on nous vous ils elles se s' très plus"
        }
        "de" => {
            "der die das den dem des ein eine einen einem einer eines im in am an auf aus bei mit nach von vom zu zum zur für über unter \
             durch gegen ohne um und oder aber dass nicht kein keine keinen mein meine sein seine ihr ihre unser unsere dieser diese dieses \
             herr frau dr sehr so"
        }
        "it" => {
            "il lo la i gli le l' un uno una un' di del dello della dei degli delle a al allo alla ai agli alle da dal dalla in nel nella \
             nei nelle con su sul sulla per tra fra e ed o ma che se non mio mia miei mie tuo tua suo sua nostro nostra questo questa quel \
             quella sig dott molto più"
        }
        "ru" => {
            "и а но в во на с со к ко о об от до из за под над при для по у не ни что как если мой моя его её их наш наша этот эта это"
        }
        "uk" => {
            "і й та а але в у на з із до від за під над при для по не ні що як якщо мій моя його її їх наш наша цей ця це"
        }
        "nl" => {
            "de het een van in op aan bij met voor door over onder uit naar te en of maar dat niet geen mijn jouw zijn haar ons onze dit die"
        }
        "pl" => {
            "i a w we na z ze do od za pod nad przy dla po o u nie ni że jak mój moja jego jej ich nasz nasza ten ta to"
        }
        "ar" => "في من إلى على عن مع أن إن أو ثم لا لم لن ما هذا هذه ذلك تلك كل بين قبل بعد",
        "he" => "של על את אל עם מן או כי לא זה זאת כל בין לפני אחרי",
        "hi" => "और या कि एक यह वह इस उस न नहीं",
        "tr" => "bir ve veya ama bu şu o çok daha en",
        _ => return false,
    };
    let word =
        word.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’').to_lowercase().replace('’', "'");
    !word.is_empty() && list.split_whitespace().any(|one| one.trim_end_matches('.') == word)
}

/// Letters as a reader counts them: a wide one is two, and a mark over another is none.
pub fn width(text: &str) -> usize {
    text.chars()
        .map(|c| match c {
            '\u{300}'..='\u{36F}' | '\u{200B}'..='\u{200F}' | '\u{FE00}'..='\u{FE0F}' => 0,
            // The marks of Arabic, of Hebrew, and the vowels over and under the letters of Thai.
            '\u{610}'..='\u{61A}' | '\u{64B}'..='\u{65F}' | '\u{591}'..='\u{5BD}' => 0,
            '\u{E31}' | '\u{E34}'..='\u{E3A}' | '\u{E47}'..='\u{E4E}' => 0,
            '\u{1100}'..='\u{115F}'
            | '\u{2E80}'..='\u{A4CF}'
            | '\u{AC00}'..='\u{D7A3}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FE30}'..='\u{FE6F}'
            | '\u{FF00}'..='\u{FF60}'
            | '\u{FFE0}'..='\u{FFE6}'
            | '\u{20000}'..='\u{3FFFD}' => 2,
            _ => 1,
        })
        .sum()
}

/// Letters in a second. A new line counts as a space.
pub fn speed(text: &str, duration: u64) -> usize {
    let letters = text.trim().chars().count() as u64;
    usize::try_from((letters * 2_000 + duration) / (2 * duration.max(1))).unwrap_or(usize::MAX)
}
