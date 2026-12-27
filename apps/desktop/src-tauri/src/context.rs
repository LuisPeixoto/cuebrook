//! The commands of what is understood of a text: review, analysis, names, cross review, and the search by meaning.

use cuebrook_core::context::Uneven;
use cuebrook_core::review::Verdict;
use cuebrook_core::{GlossaryId, LayerId, MediaId, Name, ProjectId, SuggestionId, TaskId};
use cuebrook_library::{
    AnalysisView, ContextView, CrossAsk, CrossView, IdiomView, IndexView, NearView, ReadyView, Result, ReviewAsk,
    ReviewView, StudyAsk,
};

use crate::commands::Desk;

#[tauri::command(async)]
pub fn review_text(shelf: Desk, layer: LayerId, ask: ReviewAsk) -> Result<TaskId> {
    shelf.get()?.review_text(layer, &ask)
}

#[tauri::command(async)]
pub fn read_review(shelf: Desk, layer: LayerId) -> Result<ReviewView> {
    shelf.get()?.review_view(layer)
}

/// Says how many suggestions were about a text that is not there any more.
#[tauri::command(async)]
pub fn judge_suggestions(shelf: Desk, layer: LayerId, ids: Vec<SuggestionId>, verdict: Verdict) -> Result<usize> {
    shelf.get()?.judge_suggestions(layer, &ids, verdict)
}

#[tauri::command(async)]
pub fn study_text(shelf: Desk, layer: LayerId, ask: StudyAsk) -> Result<TaskId> {
    shelf.get()?.study_text(layer, &ask)
}

#[tauri::command(async)]
pub fn read_analysis(shelf: Desk, media: MediaId) -> Result<Option<AnalysisView>> {
    shelf.get()?.analysis_view(media)
}

#[tauri::command(async)]
pub fn rename_media(shelf: Desk, media: MediaId, name: &str) -> Result<()> {
    let name = Name::new(name).map_err(cuebrook_library::Problem::Refused)?;
    shelf.get()?.change(|store, _| store.rename_media(media, &name))
}

#[tauri::command(async)]
pub fn read_context(shelf: Desk, media: MediaId) -> Result<Option<ContextView>> {
    shelf.get()?.context_view(media)
}

#[tauri::command(async)]
pub fn use_name(shelf: Desk, layer: LayerId, heard: &str, name: &str) -> Result<usize> {
    shelf.get()?.use_name(layer, heard, name)
}

#[tauri::command(async)]
pub fn keep_name(shelf: Desk, layer: LayerId, heard: &str) -> Result<()> {
    shelf.get()?.keep_name(layer, heard)
}

#[tauri::command(async)]
pub fn read_idioms(shelf: Desk, layer: LayerId) -> Result<Option<Vec<IdiomView>>> {
    shelf.get()?.idioms(layer)
}

#[tauri::command(async)]
pub fn cross_review(shelf: Desk, layer: LayerId, ask: CrossAsk) -> Result<TaskId> {
    shelf.get()?.cross_review(layer, &ask)
}

#[tauri::command(async)]
pub fn read_cross(shelf: Desk, layer: LayerId) -> Result<Option<CrossView>> {
    shelf.get()?.cross_view(layer)
}

#[tauri::command(async)]
pub fn read_uneven(shelf: Desk, project: ProjectId, language: &str) -> Result<Vec<Uneven>> {
    shelf.get()?.uneven_words(project, language)
}

#[tauri::command(async)]
pub fn read_ready_glossary(shelf: Desk) -> Result<ReadyView> {
    shelf.get()?.ready_glossary()
}

#[tauri::command(async)]
pub fn add_ready_glossary(shelf: Desk, name: &str) -> Result<GlossaryId> {
    shelf.get()?.add_ready_glossary(name)
}

#[tauri::command(async)]
pub fn find_meaning(shelf: Desk, text: &str) -> Result<Vec<NearView>> {
    shelf.get()?.find_meaning(text)
}

#[tauri::command(async)]
pub fn read_index(shelf: Desk) -> Result<IndexView> {
    shelf.get()?.index_view()
}

#[tauri::command(async)]
pub fn update_index(shelf: Desk) -> Result<Vec<TaskId>> {
    shelf.get()?.update_index()
}

/// A subject and the milliseconds of the files that speak of it.
#[tauri::command(async)]
pub fn read_themes(shelf: Desk) -> Result<Vec<(String, u64)>> {
    shelf.get()?.themes()
}

#[tauri::command(async)]
pub fn read_searches(shelf: Desk) -> Result<Vec<String>> {
    shelf.get()?.searches()
}

#[tauri::command(async)]
pub fn save_search(shelf: Desk, text: &str) -> Result<()> {
    shelf.get()?.save_search(text)
}

#[tauri::command(async)]
pub fn remove_search(shelf: Desk, text: &str) -> Result<()> {
    shelf.get()?.remove_search(text)
}
