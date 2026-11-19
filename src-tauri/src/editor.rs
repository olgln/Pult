//! "Open in VS Code" (the pane header's button): opens the session's project folder in
//! Visual Studio Code and puts the attach command (`pult attach …`, see
//! `pult_core::launch::attach_hint`) on the clipboard, so the user pastes it into the VS Code
//! terminal and gets the same session there.
//!
//! Both programs run with argument vectors (no shell): `/usr/bin/open -a "Visual Studio
//! Code" <folder>` and `/usr/bin/pbcopy` with the text on its input. The folder is always
//! absolute, so it starts with `/` and is never read as an option. A clipboard that cannot
//! be written is logged and answered with `copied: null`; the folder is open either way.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use pult_core::launch::attach_hint;
use pult_core::log::log;
use pult_core::sessions::Session;
use serde::Serialize;

use crate::sessions::SessionFeed;

/// The macOS opener.
pub const OPENER: &str = "/usr/bin/open";
/// The macOS clipboard writer.
pub const CLIPBOARD: &str = "/usr/bin/pbcopy";
/// The application `open -a` is asked for.
pub const EDITOR_APP: &str = "Visual Studio Code";

pub const NOT_LISTED: &str = "This session is not in the list any more.";
pub const NO_FOLDER: &str = "The project folder is not known.";
pub const FOLDER_GONE: &str = "The project folder does not exist any more.";
pub const OPEN_FAILED: &str = "Could not open Visual Studio Code.";

/// The answer to the UI: the text put on the clipboard, or `None` (`null`) when nothing was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EditorHandoff {
    pub copied: Option<String>,
}

/// The two programs a hand-off runs; tests pass stand-ins.
#[derive(Debug, Clone, Copy)]
pub struct Programs<'a> {
    pub opener: &'a str,
    pub clipboard: &'a str,
}

impl Programs<'static> {
    /// The system's `open` and `pbcopy`.
    pub const SYSTEM: Programs<'static> = Programs {
        opener: OPENER,
        clipboard: CLIPBOARD,
    };
}

/// Opens session `id` of the feed's list in VS Code with the system programs.
pub fn open_in_editor(feed: &SessionFeed, id: &str) -> Result<EditorHandoff, String> {
    let session = feed.session(id).ok_or(NOT_LISTED)?;
    hand_off(&session, Programs::SYSTEM)
}

/// Opens `session`'s folder with `programs.opener`, then copies its attach hint, if any,
/// with `programs.clipboard`.
pub fn hand_off(session: &Session, programs: Programs<'_>) -> Result<EditorHandoff, String> {
    let folder = project_folder(session)?;
    open_folder(programs.opener, folder).map_err(|detail| {
        log(format!(
            "editor: cannot open {}: {detail}",
            folder.display()
        ));
        OPEN_FAILED.to_string()
    })?;
    let copied = attach_hint(session).filter(|hint| {
        copy_text(programs.clipboard, hint)
            .map_err(|detail| log(format!("editor: cannot copy the attach hint: {detail}")))
            .is_ok()
    });
    log(format!(
        "editor: session {} opened in {EDITOR_APP}, copied: {copied:?}",
        session.id
    ));
    Ok(EditorHandoff { copied })
}

/// The session's folder when it is an absolute path to an existing folder.
pub fn project_folder(session: &Session) -> Result<&Path, String> {
    let folder = session
        .cwd
        .as_deref()
        .map(Path::new)
        .filter(|folder| folder.is_absolute())
        .ok_or(NO_FOLDER)?;
    if folder.is_dir() {
        Ok(folder)
    } else {
        Err(FOLDER_GONE.to_string())
    }
}

/// Runs `opener -a "Visual Studio Code" <folder>`; the detail of a failure.
pub fn open_folder(opener: &str, folder: &Path) -> Result<(), String> {
    let status = Command::new(opener)
        .args(["-a", EDITOR_APP])
        .arg(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("{opener}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{opener} exited with {status}"))
    }
}

/// Runs `clipboard` with `text` on its input; the detail of a failure.
pub fn copy_text(clipboard: &str, text: &str) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{clipboard}: {e}");
    let mut child = Command::new(clipboard)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(fail)?;
    // Dropping the pipe closes it, so the program sees the end of its input.
    let written = child
        .stdin
        .take()
        .map_or(Ok(()), |mut input| input.write_all(text.as_bytes()));
    let status = child.wait().map_err(fail)?;
    written.map_err(fail)?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{clipboard} exited with {status}"))
    }
}

#[cfg(test)]
mod tests;
