//! Commands of the terminal pane: open, type, resize and close a terminal attached to a
//! tmux session, and open a link from it.

use pult_core::log::log;
use tauri::State;
use tauri::ipc::{Channel, InvokeResponseBody};

use crate::terminal::{Attach, TermSize, Terminals, channel_sink, open_in_browser, open_terminal};

/// Opens a terminal attached to the existing tmux session `tmux_session` and returns its
/// id. Several terminals may be open at once.
#[tauri::command(async)]
pub fn terminal_open(
    attach: State<'_, Attach>,
    terminals: State<'_, Terminals>,
    tmux_session: String,
    cols: u16,
    rows: u16,
    on_data: Channel<InvokeResponseBody>,
) -> Result<u32, String> {
    let size = TermSize::new(cols, rows).map_err(|e| e.to_string())?;
    open_terminal(
        &attach,
        &terminals,
        &tmux_session,
        size,
        channel_sink(on_data),
    )
}

/// Sends typed or pasted text to a terminal. Runs on the main thread, so keystrokes stay
/// in order; it only queues the bytes.
#[tauri::command]
pub fn terminal_write(
    terminals: State<'_, Terminals>,
    id: u32,
    data: String,
) -> Result<(), String> {
    terminals
        .write(id, data.as_bytes())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn terminal_resize(
    terminals: State<'_, Terminals>,
    id: u32,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    let size = TermSize::new(cols, rows).map_err(|e| e.to_string())?;
    terminals.resize(id, size).map_err(|e| e.to_string())
}

/// Detaches the terminal; the tmux session keeps running.
#[tauri::command(async)]
pub fn terminal_close(terminals: State<'_, Terminals>, id: u32) {
    terminals.close(id);
    log(format!("terminal {id}: closed"));
}

/// Opens an `http`/`https` link in the default browser.
#[tauri::command(async)]
pub fn open_link(url: String) -> Result<(), String> {
    open_in_browser(&url)
}
