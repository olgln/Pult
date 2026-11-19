//! Putting the handler binary in place: a copy of the running program at
//! `<home>/.pult/bin/pult`, written to a temporary file beside it and renamed over it, so
//! a hook that runs meanwhile finds the old binary or the new one, never half of one.

use std::fs;
use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

use super::Failure;

/// The handler is executable by everyone and writable by the user only.
const MODE: u32 = 0o755;

/// What [`install`] did.
#[derive(Debug, PartialEq, Eq)]
pub enum Copied {
    /// The program was copied to the target.
    Fresh,
    /// The program is the target already; nothing was written.
    InPlace,
}

/// Copies `source` (the running program; `None` when unknown) to `target`, creating its
/// folder. Nothing is written when the program is unknown or is the target itself.
pub fn install(source: Option<&Path>, target: &Path) -> Result<Copied, Failure> {
    let source = source.ok_or_else(|| {
        Failure("cannot find the running pult program to install as the handler".into())
    })?;
    if same_file(source, target) {
        return Ok(Copied::InPlace);
    }
    copy(source, target).map(|()| Copied::Fresh).map_err(|e| {
        Failure(format!(
            "cannot install the handler binary at {}: {e}",
            target.display()
        ))
    })
}

/// Whether both paths exist and are the same file.
fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::metadata(a), fs::metadata(b)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
        _ => false,
    }
}

/// Copies to a temporary file in the target's folder, then renames it over the target;
/// the temporary file is removed when anything fails.
fn copy(source: &Path, target: &Path) -> io::Result<()> {
    let dir = target.parent().unwrap_or(Path::new(""));
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".pult-{}.tmp", std::process::id()));
    let _ = fs::remove_file(&tmp);
    let copied = copy_new(source, &tmp).and_then(|()| fs::rename(&tmp, target));
    if copied.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    copied
}

/// Copies `source` to `tmp` with [`MODE`], synced to disk.
fn copy_new(source: &Path, tmp: &Path) -> io::Result<()> {
    fs::copy(source, tmp)?;
    fs::set_permissions(tmp, fs::Permissions::from_mode(MODE))?;
    fs::File::open(tmp)?.sync_all()
}
