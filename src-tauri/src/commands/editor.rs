//! The pane header's "Open in VS Code": the session's folder in VS Code, the attach command
//! on the clipboard.

use tauri::State;

use crate::editor::EditorHandoff;
use crate::sessions::SessionFeed;

/// Opens session `id`'s project folder in VS Code and copies `pult attach …` when the
/// session can be attached to. `Err` with a message for the user when the session or its
/// folder is gone or VS Code cannot be opened.
#[tauri::command(async)]
pub fn open_in_editor(feed: State<'_, SessionFeed>, id: String) -> Result<EditorHandoff, String> {
    crate::editor::open_in_editor(&feed, &id)
}
