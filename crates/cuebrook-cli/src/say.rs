//! What the command says, in the language of the computer: Portuguese, or English for everyone else.

use cuebrook_library::Problem;

pub struct Words {
    pub transcription: &'static str,
    pub translation: &'static str,
    pub preparing: &'static str,
    pub made: &'static str,
    pub no_model: &'static str,
    pub no_text: &'static str,
    pub here: &'static str,
    pub bringing: &'static str,
    pub good: &'static str,
}

const PT: Words = Words {
    transcription: "transcrição",
    translation: "tradução",
    preparing: "preparo",
    made: "Criados",
    no_model: "Nenhum modelo de transcrição está instalado. Baixe um: cuebrook models get whisper-base",
    no_text: "Ninguém fala neste arquivo.",
    here: "instalado",
    bringing: "baixando",
    good: "Tudo certo",
};
const EN: Words = Words {
    transcription: "transcription",
    translation: "translation",
    preparing: "preparation",
    made: "Made",
    no_model: "No model of transcription is installed. Bring one: cuebrook models get whisper-base",
    no_text: "Nobody speaks in this file.",
    here: "installed",
    bringing: "downloading",
    good: "All good",
};

fn portuguese() -> bool {
    // As every program of a terminal: the first one that is set decides.
    let found = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|name| std::env::var(name).ok().filter(|text| !text.is_empty()));
    found.is_some_and(|text| text.starts_with("pt"))
}

pub fn words() -> &'static Words {
    if portuguese() { &PT } else { &EN }
}

pub fn problem(problem: &Problem) -> String {
    let (pt, en) = match problem {
        Problem::FileMissing | Problem::NotFound => ("O arquivo não foi encontrado.", "The file was not found."),
        Problem::ToolsMissing => (
            "Faltam programas do Cuebrook ao lado deste comando. Instale o aplicativo de novo.",
            "Programs of Cuebrook are missing beside this command. Install the app again.",
        ),
        Problem::ModelMissing => {
            ("O modelo não está instalado. Veja: cuebrook models", "The model is not installed. See: cuebrook models")
        }
        Problem::ModelDamaged => ("O arquivo do modelo está danificado.", "The file of the model is damaged."),
        Problem::OutOfMemory => {
            ("Faltou memória. Use um modelo menor.", "There was not enough memory. Use a smaller model.")
        }
        Problem::DiskFull => ("O disco está cheio.", "The disk is full."),
        Problem::NoPermission => {
            ("O sistema não deixou ler ou gravar aqui.", "The system did not let it read or write here.")
        }
        Problem::Network | Problem::Offline => ("A internet não respondeu.", "The internet did not answer."),
        Problem::SameLanguage => ("O texto já está neste idioma.", "The text is already in this language."),
        Problem::NoText => (PT.no_text, EN.no_text),
        Problem::NotSubtitles => {
            ("O arquivo não tem legendas que se possam ler.", "The file has no subtitles that can be read.")
        }
        other => return format!("{other:?}"),
    };
    if portuguese() { pt.into() } else { en.into() }
}
