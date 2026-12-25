/// Puts the names a person expects inside a sentence, in the language of the recording.
///
/// The model imitates what it believes it wrote before. A bare list of names teaches it to write lists: in eight minutes of Portuguese,
/// the full stops fell from 85 to 5. The same names inside a sentence kept the punctuation, and more of them came out right.
pub fn context(names: &str, language: Option<&str>) -> String {
    let names =
        names.split([',', ';', '\n']).map(str::trim).filter(|name| !name.is_empty()).collect::<Vec<_>>().join(", ");
    let names = names.trim_end_matches('.');
    if names.is_empty() {
        return String::new();
    }
    match language {
        Some("pt") => format!("Olá! Nesta gravação, falamos de {names}. Vamos começar."),
        Some("en") => format!("Hello! In this recording, we talk about {names}. Let us begin."),
        Some("es") => format!("¡Hola! En esta grabación, hablamos de {names}. Vamos a empezar."),
        Some("fr") => format!("Bonjour ! Dans cet enregistrement, nous parlons de {names}. Commençons."),
        Some("de") => format!("Hallo! In dieser Aufnahme sprechen wir über {names}. Fangen wir an."),
        Some("it") => format!("Ciao! In questa registrazione parliamo di {names}. Cominciamo."),
        // A sentence in the wrong language would pull the text to it.
        _ => format!("{names}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_go_in_a_sentence_of_the_language() {
        let names = " Bazzite,CachyOS ;\n Zorin OS., ";
        assert_eq!(
            context(names, Some("pt")),
            "Olá! Nesta gravação, falamos de Bazzite, CachyOS, Zorin OS. Vamos começar."
        );
        assert_eq!(context(names, None), "Bazzite, CachyOS, Zorin OS.");
        assert_eq!(context(" , ;", Some("pt")), "");
    }
}
