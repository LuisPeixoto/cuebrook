//! What the interface may ask about plugins. The rules are in `cuebrook-library` and `cuebrook-plugins`.

use std::path::PathBuf;
use std::sync::Arc;

use cuebrook_library::{Export, Extensions, Models, Offer, PLUGIN_LIST, PluginView, Problem, Result};
use cuebrook_plugins::{Allowed, Plugins, Version};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use tauri_plugin_dialog::DialogExt;

use crate::commands::Desk;
use crate::settings;

type Box<'a> = State<'a, Arc<Extensions>>;

/// The program for a terminal. It is also the box where a plugin runs.
pub fn command() -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|app| Some(app.parent()?.to_owned())).unwrap_or_default();
    beside.join(format!("cuebrook-cli{}", std::env::consts::EXE_SUFFIX))
}

/// As the models, the same for the whole life of the app.
pub fn extensions_of<R: Runtime>(app: &AppHandle<R>, models: &Arc<Models>) -> Arc<Extensions> {
    if let Some(extensions) = app.try_state::<Arc<Extensions>>() {
        return Arc::clone(&extensions);
    }
    let dir = settings::data_dir().unwrap_or_else(std::env::temp_dir).join("plugins");
    let version = env!("CARGO_PKG_VERSION").parse().unwrap_or(Version(0, 0, 0));
    let plugins = Arc::new(Plugins::open(&dir, version));
    models.with_plugins(Arc::clone(&plugins));
    let extensions = Arc::new(Extensions::new(plugins, command(), models.network(), crate::speech::vault()));
    app.manage(Arc::clone(&extensions));
    extensions
}

/// Models can come and go with a plugin.
fn changed<R: Runtime>(app: &AppHandle<R>) {
    let _ = app.emit("cuebrook", serde_json::json!({ "kind": "models" }));
}

#[tauri::command(async)]
pub fn read_plugins(all: Box) -> Vec<PluginView> {
    all.views()
}

/// Asks for a file, and installs it. None when nothing was chosen.
#[tauri::command(async)]
pub fn install_plugin<R: Runtime>(app: AppHandle<R>, all: Box, title: String) -> Result<Option<PluginView>> {
    let chosen = match crate::self_check::chosen_files() {
        Some(files) => files.into_iter().next(),
        None => {
            let dialog = app.dialog().file().set_title(title).add_filter("Plugin", &["cueplugin"]);
            dialog.blocking_pick_file().and_then(|path| path.into_path().ok())
        }
    };
    let Some(file) = chosen else { return Ok(None) };
    let one = all.install(&file)?;
    changed(&app);
    Ok(Some(one))
}

#[tauri::command(async)]
pub fn turn_plugin<R: Runtime>(app: AppHandle<R>, all: Box, id: &str, on: bool) -> Result<()> {
    all.plugins.turn(id, on)?;
    changed(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn allow_plugin(all: Box, id: &str, allowed: Allowed) -> Result<()> {
    Ok(all.plugins.allow(id, allowed)?)
}

#[tauri::command(async)]
pub fn remove_plugin<R: Runtime>(app: AppHandle<R>, all: Box, id: &str) -> Result<()> {
    all.remove(id)?;
    changed(&app);
    Ok(())
}

/// An empty key takes the one that is there away.
#[tauri::command(async)]
pub fn set_plugin_key(all: Box, id: &str, key: &str) -> Result<()> {
    all.set_key(id, key)
}

/// The list of plugins that was kept, or a new one when the person asks for it.
#[tauri::command(async)]
pub fn read_offers(all: Box, models: State<'_, Arc<Models>>, ask: bool) -> Result<Option<Vec<Offer>>> {
    if ask { all.ask_offers(&models.network(), PLUGIN_LIST).map(Some) } else { Ok(all.offers()) }
}

#[tauri::command(async)]
pub fn bring_plugin<R: Runtime>(
    app: AppHandle<R>,
    all: Box,
    models: State<'_, Arc<Models>>,
    id: &str,
) -> Result<PluginView> {
    let one = all.bring(&models.network(), id)?;
    changed(&app);
    Ok(one)
}

/// Asks where, and gives a text to a plugin of export. None when no place was chosen.
#[tauri::command(async)]
pub fn export_with_plugin<R: Runtime>(
    app: AppHandle<R>,
    shelf: Desk,
    all: Box,
    id: &str,
    format: &str,
    exports: Vec<Export>,
    title: String,
) -> Result<Option<Vec<String>>> {
    let library = shelf.get()?;
    let chosen = match crate::self_check::chosen_files() {
        Some(files) => files.into_iter().next().and_then(|file| Some(file.parent()?.to_owned())),
        None => app.dialog().file().set_title(title).blocking_pick_folder().and_then(|path| path.into_path().ok()),
    };
    let Some(folder) = chosen else { return Ok(None) };
    let mut made = Vec::new();
    for export in &exports {
        made.extend(library.export_with(&all, id, format, export, &folder)?);
    }
    if made.is_empty() { Err(Problem::NothingToMake) } else { Ok(Some(made)) }
}
