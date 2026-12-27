//! The ready glossary of countries, offices, organisations and terms. It comes in as any other: a person changes it, and it is only a start.

use std::collections::HashSet;

use cuebrook_core::review::plain;
use cuebrook_core::{Glossary, GlossaryId, ProjectId, Term, TermId};
use serde::{Deserialize, Serialize};

use crate::translation::in_language;
use crate::{Library, Problem, Result};

const DATA: &str = include_str!("../data/geopolitics.json");

#[derive(Deserialize)]
struct Data {
    made: String,
    terms: Vec<Raw>,
}

#[derive(Deserialize)]
struct Raw {
    text: String,
    category: cuebrook_core::Category,
    rule: cuebrook_core::Rule,
    #[serde(default)]
    translations: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    office: Option<cuebrook_core::Office>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReadyView {
    pub terms: usize,
    /// The day when it was made, as `2026-12-27`.
    pub made: String,
    /// The glossary where it already is.
    pub there: Option<GlossaryId>,
}

fn data() -> Result<Data> {
    serde_json::from_str(DATA).map_err(|_| Problem::Unexpected("glossary: the ready one".into()))
}

/// The day of the one that comes with the app.
pub(crate) fn made() -> String {
    data().map(|data| data.made).unwrap_or_default()
}

/// Whether a text is a glossary as this one.
pub(crate) fn check(text: &str) -> Result<()> {
    let data: Data = serde_json::from_str(text).map_err(|_| Problem::NotAGlossary)?;
    if data.terms.is_empty() || data.made.len() != 10 { Err(Problem::NotAGlossary) } else { Ok(()) }
}

impl Library {
    /// The one that arrived after the app, when there is one, or the one that came with it.
    fn ready_data(&self) -> Result<Data> {
        let text = std::fs::read_to_string(self.dir.join("components").join("geopolitics.json")).ok();
        let arrived: Option<Data> = text.and_then(|text| serde_json::from_str(&text).ok());
        let own = data()?;
        Ok(arrived.filter(|one| one.made > own.made).unwrap_or(own))
    }
}

/// Letters that fit in what an engine is told to expect.
const EXPECTED: usize = 600;

/// The names that a project expects, in the language that is spoken. The glossaries of the project come first, and one with a thousand terms says
/// nothing about this recording.
pub(crate) fn expected(glossaries: &[Glossary], project: ProjectId, language: Option<&str>, already: &str) -> String {
    let mut out = already.trim().trim_end_matches(',').to_owned();
    let mut there: HashSet<String> = out.split(',').map(plain).collect();
    let mut mine: Vec<_> = glossaries.iter().filter(|one| one.projects.contains(&project)).collect();
    mine.extend(glossaries.iter().filter(|one| one.projects.is_empty() && one.terms.len() <= 60));
    for term in mine.into_iter().filter(|one| one.terms.len() <= 200).flat_map(|one| &one.terms) {
        let name = language.and_then(|language| in_language(term, language)).unwrap_or(&term.text);
        // A term in another alphabet would make the model write in it.
        if !there.insert(plain(name)) || out.len() + name.len() + 2 > EXPECTED {
            continue;
        }
        if !out.is_empty() {
            out.push_str(", ");
        }
        out.push_str(name);
    }
    out
}

impl Library {
    pub fn ready_glossary(&self) -> Result<ReadyView> {
        let data = self.ready_data()?;
        let marks: HashSet<_> =
            data.terms.iter().filter(|one| one.office.is_some()).take(40).map(|one| &one.text).collect();
        // It is known by its people, because its name and its terms can change.
        let there =
            self.store().glossaries()?.into_iter().find(|glossary| {
                glossary.terms.iter().filter(|term| marks.contains(&term.text)).count() * 2 > marks.len()
            });
        Ok(ReadyView { terms: data.terms.len(), made: data.made, there: there.map(|one| one.id) })
    }

    /// Brings the ready glossary in, for every project. Its name comes from the interface, in the language of the person.
    pub fn add_ready_glossary(&self, name: &str) -> Result<GlossaryId> {
        let id = GlossaryId::new();
        let terms = self
            .ready_data()?
            .terms
            .into_iter()
            .map(|one| Term {
                id: TermId::new(),
                text: one.text,
                rule: one.rule,
                translations: one.translations,
                wrong: Vec::new(),
                note: String::new(),
                category: Some(one.category),
                office: one.office,
            })
            .collect();
        self.save_glossary(&Glossary { id, name: name.to_owned(), projects: Vec::new(), terms })?;
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use cuebrook_core::{Category, Rule};

    use super::*;

    #[test]
    fn every_term_of_the_ready_glossary_is_whole() {
        let data = data().unwrap();
        assert!(data.terms.len() > 900 && data.made.len() == 10);
        for one in &data.terms {
            assert!(!one.text.trim().is_empty() && one.rule == Rule::Translate, "{}", one.text);
            assert!(one.translations.contains_key("pt-BR"), "{} is not in Portuguese", one.text);
            assert!(one.translations.keys().all(|code| cuebrook_core::language_name(code).is_some()), "{}", one.text);
            assert_eq!(one.office.is_some(), one.category == Category::Official, "{}", one.text);
            if let Some(office) = &one.office {
                assert!(office.since.len() == 10 && office.checked.len() == 10, "{}", one.text);
                assert!(office.source.starts_with("https://www.wikidata.org/wiki/Q"), "{}", one.text);
                assert!(!office.title.is_empty(), "{}", one.text);
            }
        }
        let count = |kind| data.terms.iter().filter(|one| one.category == kind).count();
        assert!(count(Category::Place) > 350 && count(Category::Official) > 250 && count(Category::Acronym) > 25);
    }

    #[test]
    fn a_project_expects_its_own_names_and_not_the_ones_of_the_world() {
        let project = ProjectId::new();
        let term = |text: &str| Term {
            id: TermId::new(),
            text: text.into(),
            rule: Rule::Translate,
            translations: [("pt-BR".to_owned(), format!("{text} em português"))].into(),
            wrong: Vec::new(),
            note: String::new(),
            category: None,
            office: None,
        };
        let glossary = |projects: Vec<ProjectId>, terms: Vec<Term>| Glossary {
            id: GlossaryId::new(),
            name: "x".into(),
            projects,
            terms,
        };
        let many: Vec<_> = (0..900).map(|at| term(&format!("Nome {at}"))).collect();
        let list = [glossary(Vec::new(), many), glossary(vec![project], vec![term("Tomás Reis"), term("dam")])];
        assert_eq!(expected(&list, project, None, "Ponte Velha, dam"), "Ponte Velha, dam, Tomás Reis");
        assert_eq!(expected(&list, project, Some("pt"), ""), "Tomás Reis em português, dam em português");
        assert_eq!(expected(&list, ProjectId::new(), None, ""), "");
    }
}
