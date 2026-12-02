//! Commands about the app itself.

/// The Pult version, shown in the window.
#[tauri::command]
pub fn app_version() -> String {
    pult_core::version().to_string()
}
