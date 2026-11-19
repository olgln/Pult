//! `pult hooks install | uninstall [--yes]`: without `--yes` a dry run that shows the
//! exact change and writes nothing; with it, the change itself. Install puts the handler
//! binary in place first, so the hooks never point at a missing program; uninstall leaves
//! the binary where it is.

use std::fs;
use std::path::{Path, PathBuf};

use pult_core::hooks::settings::{self, Action, Plan};
use pult_core::processes::ProcessTable;

use super::binary::{self, Copied};
use super::{Failure, Outcome, Places, stamp};
use crate::context::Context;

/// Shows what `action` would change, where the backup and the handler would go, and
/// writes nothing.
pub fn dry_run<P: ProcessTable>(ctx: &Context<P>, places: &Places, action: Action) -> Outcome {
    let plan = settings::plan(&places.settings, action)?;
    let binary = places.binary.display();
    if !plan.changed() {
        let next = match action {
            Action::Install => format!(
                " Run 'pult hooks install --yes' to refresh the handler binary at {binary}."
            ),
            Action::Uninstall => String::new(),
        };
        return Ok(lines([
            unchanged(action, &places.settings),
            format!("Nothing was written.{next}"),
        ]));
    }
    let backup = match backup_path(&places.settings, &stamp(ctx)) {
        Some(backup) => format!("Backup: {}", backup.display()),
        None => "Backup: none, the file does not exist yet".to_string(),
    };
    let handler = match action {
        Action::Install => format!("Handler binary: would be copied to {binary}"),
        Action::Uninstall => format!("Handler binary: {binary} would be left in place"),
    };
    Ok(lines([
        change(places, &plan),
        backup,
        handler,
        format!(
            "Nothing was written. Run 'pult hooks {} --yes' to apply.",
            verb(action)
        ),
    ]))
}

/// Carries out `action`: for install the handler binary first, then the settings, after a
/// backup. Invalid settings stop it before anything is written.
pub fn apply<P: ProcessTable>(ctx: &Context<P>, places: &Places, action: Action) -> Outcome {
    let plan = settings::plan(&places.settings, action)?;
    let copied = match action {
        Action::Install => Some(binary::install(ctx.exe.as_deref(), &places.binary)?),
        Action::Uninstall => None,
    };
    let backup = settings::apply(&places.settings, &plan, &stamp(ctx)).map_err(|e| {
        let failure = Failure::from(e);
        match copied {
            Some(_) => Failure(format!(
                "{}; the handler binary was installed at {}, but the settings were not changed",
                failure.0,
                places.binary.display()
            )),
            None => failure,
        }
    })?;
    let binary = places.binary.display();
    let handler = match copied {
        Some(Copied::Fresh) => format!("Handler binary: copied to {binary}"),
        Some(Copied::InPlace) => format!("Handler binary: {binary} is this program, left as is"),
        None => format!("Handler binary: {binary} was left in place"),
    };
    if !plan.changed() {
        return Ok(lines([unchanged(action, &places.settings), handler]));
    }
    let backup = match backup {
        Some(backup) => format!("Backup: {}", backup.display()),
        None => "Backup: none, the file did not exist".to_string(),
    };
    Ok(lines([
        change(places, &plan),
        backup,
        handler,
        "Running sessions pick up the change by themselves within a few seconds, or after a \
         restart."
            .to_string(),
    ]))
}

/// The text of `parts`, one per line.
fn lines<const N: usize>(parts: [String; N]) -> String {
    let mut text = parts.join("\n");
    text.push('\n');
    text
}

fn verb(action: Action) -> &'static str {
    match action {
        Action::Install => "install",
        Action::Uninstall => "uninstall",
    }
}

/// The line for an action that has nothing to change in the settings.
fn unchanged(action: Action, path: &Path) -> String {
    match action {
        Action::Install => format!("Pult hooks are already installed in {}.", path.display()),
        Action::Uninstall => format!(
            "Pult hooks are not installed in {}; nothing to remove.",
            path.display()
        ),
    }
}

/// The settings path and the changed lines (several lines, no trailing newline).
fn change(places: &Places, plan: &Plan) -> String {
    format!(
        "Settings file: {}\nChange:\n{}",
        places.settings.display(),
        plan.diff().trim_end_matches('\n')
    )
}

/// Where `settings::apply` would put the backup of `path`: beside the real file (through
/// a symlink), named `<name>.pult-backup-<stamp>`; `None` when there is no file to back up.
fn backup_path(path: &Path, stamp: &str) -> Option<PathBuf> {
    let target = fs::canonicalize(path).ok()?;
    let mut name = target.into_os_string();
    name.push(format!(".pult-backup-{stamp}"));
    Some(PathBuf::from(name))
}
