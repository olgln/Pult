//! The settings dialog: Pult's own preferences, read from and written to the preferences
//! file on every call (nothing is cached).

use pult_core::log::log;
use pult_core::prefs::Prefs;
use tauri::State;

use crate::app::PrefsFile;

/// The current preferences: the defaults where the file is missing or a field is not good.
#[tauri::command(async)]
pub fn prefs_get(file: State<'_, PrefsFile>) -> Result<Prefs, String> {
    Ok(Prefs::load(&file.0))
}

/// Saves `prefs`, every number brought within its limits, and answers with what was saved.
/// `Err` (logged) when the file cannot be written.
#[tauri::command(async)]
pub fn prefs_set(file: State<'_, PrefsFile>, prefs: Prefs) -> Result<Prefs, String> {
    let prefs = prefs.normalized();
    prefs.save(&file.0).map_err(|err| {
        log(format!("prefs: cannot save {}: {err}", file.0.display()));
        format!("Cannot save the settings: {err}")
    })?;
    Ok(prefs)
}
