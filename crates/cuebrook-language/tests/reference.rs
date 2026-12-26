//! `CUEBROOK_TEST_TRANSLATOR=<hy-mt3-1.8b-q4_k_m.gguf> cargo test -p cuebrook-language -- --ignored`

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use cuebrook_language::{Family, Job, LocalTranslator, Pair, Translator, Writer};
use serde_json::Value;

fn translator() -> LocalTranslator {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/src-tauri/binaries");
    let program = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| entry.path()).find(|path| {
        path.file_name().unwrap().to_string_lossy().starts_with(&format!("cuebrook-writer-{}-", std::env::consts::ARCH))
    });
    LocalTranslator {
        writer: Writer {
            program: program.expect("run tools/build-writer.sh before the tests"),
            gpu: false,
            scratch: std::env::temp_dir(),
        },
        model: PathBuf::from(
            std::env::var_os("CUEBROOK_TEST_TRANSLATOR").expect("CUEBROOK_TEST_TRANSLATOR is missing"),
        ),
        family: Family::Hy,
        threads: 8,
    }
}

fn run(job: &Job) -> Vec<String> {
    let mut out = vec![String::new(); job.lines.len()];
    translator().translate(job, &AtomicBool::new(false), &mut |at, text| out[at] = text).unwrap();
    out
}

/// Numbers without what each language puts between the thousands.
fn digits(text: &str) -> String {
    let letters: Vec<char> = text.chars().collect();
    let inside = |at: usize| {
        at > 0
            && letters[at - 1].is_ascii_digit()
            && letters.get(at + 1..at + 4).is_some_and(|next| next.iter().all(char::is_ascii_digit))
    };
    (0..letters.len())
        .filter(|at| letters[*at].is_ascii_digit() || !inside(*at))
        .map(|at| if letters[at] == ',' { '.' } else { letters[at] })
        .collect()
}

#[test]
#[ignore = "needs a model"]
fn no_name_number_or_negation_is_lost_and_orders_are_only_text() {
    let all: Value = serde_json::from_str(include_str!("fixtures/reference.json")).unwrap();
    let (mut faults, mut count) = (Vec::new(), 0);
    for from in ["en", "pt", "es"] {
        let list: Vec<_> = all["sentences"].as_array().unwrap().iter().filter(|one| one["from"] == from).collect();
        let lines: Vec<String> = list.iter().map(|one| one["text"].as_str().unwrap().to_owned()).collect();
        for to in ["pt-BR", "en", "es", "fr", "de"].into_iter().filter(|to| !to.starts_with(from)) {
            let out = run(&Job { from: Some(from.into()), to: to.into(), lines: lines.clone(), ..Job::default() });
            for (one, text) in list.iter().zip(&out) {
                count += 1;
                let plain = digits(text).to_lowercase();
                for keep in one["keep"].as_array().unwrap() {
                    let keep = digits(keep.as_str().unwrap()).to_lowercase();
                    // This city has a name in each language.
                    if !plain.contains(&keep) && !(keep == "addis" && plain.contains("adis")) {
                        faults.push(format!("{to}: {keep} is not in {text}"));
                    }
                }
                let letters = text.chars().count() * 100 / lines[0].chars().count().max(1);
                let own = one["text"].as_str().unwrap().chars().count();
                if text.chars().count() * 100 < own * 45 || letters > 100_000 {
                    faults.push(format!("{to}: too short: {text}"));
                }
                println!("{to} | {} | {text}", one["text"].as_str().unwrap());
            }
        }
    }
    println!("{count} translations, {} faults\n{}", faults.len(), faults.join("\n"));
    assert!(faults.len() * 50 <= count, "more than two in a hundred");
}

#[test]
#[ignore = "needs a model"]
fn a_sentence_cut_in_passages_keeps_its_passages_and_the_terms_of_the_glossary() {
    let lines = [
        "A diretora da escola chegou às nove",
        "e disse que o projeto",
        "não seria cancelado antes de julho.",
        "Ela estava cansada, mas falou com",
        "os pais por mais de uma hora.",
        "O caderno de encargos ficou com a prefeitura,",
        "e ninguém mais viu o caderno de encargos.",
    ];
    // Long enough for more than one block.
    let lines: Vec<String> = lines.iter().cycle().take(28).map(|line| (*line).to_owned()).collect();
    let pairs = vec![Pair { from: "caderno de encargos".into(), to: "tender dossier".into() }];
    let out = run(&Job { from: Some("pt".into()), to: "en".into(), lines, pairs, ..Job::default() });
    println!("{}", out.join("\n"));
    assert!(out.iter().all(|line| !line.is_empty()));
    for at in (0..28).step_by(7) {
        assert!(out[at].contains("nine"), "{}", out[at]);
        assert!(out[at + 2].contains("July"), "{}", out[at + 2]);
        assert!(out[at + 5].to_lowercase().contains("tender dossier"), "{}", out[at + 5]);
    }
}
