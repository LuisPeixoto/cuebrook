//! The shell of the app: it opens the window and answers the few commands the interface may call.

mod automation;
mod awake;
mod captions;
mod commands;
mod context;
mod dub;
mod editor;
mod plugins;
mod recording;
mod self_check;
mod settings;
mod sound;
mod speech;
mod text;
mod updates;
mod video;
mod voices;

use tauri::{AppHandle, DragDropEvent, Emitter, Manager, Theme, WebviewWindow, WindowEvent};

#[tauri::command]
fn load_settings() -> Result<Option<String>, String> {
    settings::load(&settings::data_dir().ok_or("The system did not say where to keep the settings.")?)
}

#[tauri::command]
fn save_settings(text: String) -> Result<(), String> {
    settings::save(&settings::data_dir().ok_or("The system did not say where to keep the settings.")?, &text)
}

/// The title bar belongs to the system, so it is told which theme the app shows. "system" gives the choice back to it.
#[tauri::command]
fn set_window_theme(window: WebviewWindow, theme: &str) -> Result<(), String> {
    let theme = match theme {
        "light" => Some(Theme::Light),
        "dark" => Some(Theme::Dark),
        "system" => None,
        _ => return Err("This theme does not exist.".into()),
    };
    window.set_theme(theme).map_err(|error| format!("The window did not change its theme: {error}."))
}

#[tauri::command]
fn self_check_task() -> Option<String> {
    self_check::task()
}

#[tauri::command]
fn finish_self_check(app: AppHandle, passed: bool, report: String) -> Result<(), String> {
    self_check::finish(&app, passed, &report)
}

/// Opens the app and returns when its window closes.
pub fn run() {
    let mut app = tauri::Builder::default();
    if cfg!(target_os = "linux") {
        app = app.plugin(captions::films_by_the_web());
    }
    let app = app
        .plugin(tauri_plugin_dialog::init())
        .manage(automation::Automation::default())
        .manage(updates::Restart::default())
        .manage(updates::Leaving::default())
        .manage(speech::Near::default())
        .manage(awake::Awake::default())
        .manage(editor::Sound::default())
        .manage(editor::Asked::default())
        .register_asynchronous_uri_scheme_protocol("cuebrook", |context, ask, answer| {
            let app = context.app_handle().clone();
            // A picture of the light preview takes a moment to be made, and the window never waits for it.
            std::thread::spawn(move || answer.respond(captions::film(&app, &ask)));
        })
        .invoke_handler(tauri::generate_handler![
            load_settings,
            save_settings,
            set_window_theme,
            self_check_task,
            finish_self_check,
            commands::library_state,
            commands::restore_backup,
            commands::read_library,
            commands::create_project,
            commands::edit_project,
            commands::duplicate_project,
            commands::move_project,
            commands::mark_favorite,
            commands::archive_project,
            commands::bin_project,
            commands::unbin_project,
            commands::remove_project,
            commands::protect_project,
            commands::change_password,
            commands::unprotect_project,
            commands::close_project,
            commands::open_project,
            commands::remove_closed,
            commands::close_protected,
            commands::create_folder,
            commands::rename_folder,
            commands::move_folder,
            commands::remove_folder,
            commands::create_tag,
            commands::remove_tag,
            commands::read_project,
            commands::choose_media,
            commands::read_import,
            commands::cancel_import,
            commands::accept_import,
            commands::read_media,
            commands::remove_media,
            commands::choose_track,
            commands::prepare_again,
            commands::find_media,
            commands::read_waveform,
            commands::read_picture,
            commands::read_cover,
            commands::read_health,
            commands::read_log,
            commands::check_library,
            commands::read_report,
            commands::save_report,
            commands::open_folder,
            commands::open_page,
            commands::read_licence,
            speech::try_sample,
            speech::measure_model,
            speech::read_acceleration,
            speech::set_acceleration,
            speech::set_tasks,
            speech::forget_proofs,
            speech::read_models,
            speech::download_model,
            speech::stop_download,
            speech::remove_model,
            speech::verify_model,
            speech::import_model,
            speech::find_models,
            speech::bring_models,
            speech::set_offline,
            speech::read_hardware,
            awake::keep_awake,
            text::read_layers,
            text::read_layer,
            text::main_layer,
            text::change_text,
            text::undo_text,
            text::choose_layer,
            text::rename_layer,
            text::remove_layer,
            text::translate,
            text::translate_after,
            text::translate_again,
            text::read_glossaries,
            text::save_glossary,
            text::remove_glossary,
            text::read_choices,
            text::set_choices,
            text::import_terms,
            text::open_subtitles,
            text::opened_subtitles,
            text::keep_subtitles,
            text::convert_subtitles,
            text::read_text,
            text::export_text,
            editor::play_sound,
            editor::pause_sound,
            editor::read_speakers,
            editor::new_speaker,
            editor::save_speaker,
            editor::merge_speakers,
            recording::read_devices,
            recording::try_sources,
            recording::read_levels,
            recording::start_recording,
            recording::read_recording,
            recording::pause_recording,
            recording::set_recording_gain,
            recording::mark_recording,
            recording::finish_recording,
            recording::drop_recording,
            recording::erase_recording,
            recording::read_left_recordings,
            recording::recover_recording,
            recording::forget_recording,
            recording::open_captions,
            recording::close_captions,
            recording::drag_captions,
            recording::nudge_captions,
            recording::fit_captions,
            recording::show_main,
            context::review_text,
            context::read_review,
            context::judge_suggestions,
            context::study_text,
            context::read_analysis,
            context::rename_media,
            context::read_context,
            context::use_name,
            context::keep_name,
            context::read_idioms,
            context::cross_review,
            context::read_cross,
            context::read_uneven,
            context::read_ready_glossary,
            context::add_ready_glossary,
            context::find_meaning,
            context::read_index,
            context::update_index,
            context::read_themes,
            context::read_searches,
            context::save_search,
            context::remove_search,
            dub::read_dub,
            dub::set_dub,
            dub::make_dub,
            dub::save_dub,
            sound::read_sound,
            sound::set_sound,
            sound::listen_to_sound,
            sound::treat_sound,
            sound::drop_treated,
            sound::save_sound,
            sound::save_treatment,
            sound::remove_treatment,
            sound::read_treated_waveform,
            voices::read_voices,
            voices::find_speakers,
            voices::forget_voices,
            editor::compare_transcripts,
            editor::settle_transcripts,
            editor::find_text,
            editor::find_files,
            editor::replace_text,
            editor::read_edits,
            editor::read_differences,
            editor::restore_text,
            editor::hear_again,
            editor::align_words,
            editor::other_languages,
            editor::batch_names,
            editor::export_batch,
            editor::share_sizes,
            editor::share_project,
            editor::bring_project,
            editor::read_backups,
            editor::set_backup_plan,
            editor::choose_backup_folder,
            editor::back_up,
            editor::restore_from_backup,
            captions::make_captions,
            captions::caption_states,
            captions::read_captions,
            captions::follow_text,
            captions::keep_captions,
            captions::set_rules,
            captions::fix_captions,
            captions::read_solution,
            captions::accept_caption,
            captions::set_style,
            captions::read_styles,
            captions::save_style,
            captions::remove_style,
            captions::read_fonts,
            captions::draw_caption,
            captions::draw_sample,
            video::read_video,
            video::choose_video_folder,
            video::open_video_folder,
            video::choose_sound,
            video::render_video,
            video::render_sample,
            speech::read_providers,
            speech::save_key,
            speech::remove_key,
            speech::set_provider,
            speech::test_provider,
            speech::read_connections,
            speech::read_tasks,
            speech::transcribe,
            speech::pause_task,
            speech::resume_task,
            speech::cancel_task,
            speech::retry_task,
            speech::prioritize_task,
            speech::hide_finished,
            speech::forget_finished,
            speech::save_table,
            speech::notify,
            speech::read_transcript,
            plugins::read_plugins,
            plugins::install_plugin,
            plugins::turn_plugin,
            plugins::allow_plugin,
            plugins::remove_plugin,
            plugins::set_plugin_key,
            plugins::read_offers,
            plugins::bring_plugin,
            plugins::export_with_plugin,
            automation::read_automation,
            automation::set_automation,
            automation::choose_watched_folder,
            automation::renew_password,
            automation::read_password,
            automation::set_command,
            updates::read_updates,
            updates::look_for_updates,
            updates::set_update_plan,
            updates::bring_update,
            updates::bring_component,
            updates::install_update,
            updates::read_leaving,
            updates::uninstall,
        ])
        .on_window_event(|window, event| {
            // Closing the window would end the recording without a word. The interface asks what to do.
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.label() == "main"
                && commands::is_recording(window.app_handle())
            {
                api.prevent_close();
                let _ = window.app_handle().emit("cuebrook", serde_json::json!({ "kind": "closing" }));
            }
            if let WindowEvent::DragDrop(event) = event {
                match event {
                    DragDropEvent::Enter { .. } => commands::dragging(window.app_handle(), true),
                    DragDropEvent::Drop { paths, .. } => {
                        commands::dragging(window.app_handle(), false);
                        commands::dropped(window.app_handle(), paths.clone());
                    }
                    DragDropEvent::Leave => commands::dragging(window.app_handle(), false),
                    _ => {}
                }
            }
        })
        .setup(|app| {
            self_check::hear_a_file();
            commands::open_library(app.handle());
            editor::watch_backups(app.handle());
            automation::start(app.handle());
            updates::start(app.handle());
            self_check::watch(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                editor::close_sound(app);
                automation::stop(app);
                commands::close_library(app);
                if !updates::leave(app) {
                    updates::finish(app);
                }
            }
        }),
        Err(error) => {
            eprintln!("Cuebrook could not open its window: {error}");
            std::process::exit(1);
        }
    }
}
