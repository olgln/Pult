//! Test helpers shared by every test in the workspace; nothing here ships in a build.
//!
//! Compiled for this crate's own tests and, through the `testing` feature, for the tests of
//! the app and the CLI (both enable it in `[dev-dependencies]` only). [`PrivateServer`] is a
//! private tmux server per test, never the user's; [`TempDir`] a scratch folder removed on
//! drop, and [`names`] the sorted names in a folder; [`FakeHome`] a temp home with Claude
//! Code's files (and Pult's hook records and seen file) written into it; [`StandIn`] a
//! harmless stand-in for `claude`;
//! [`FakeProcesses`] a process table with fixed answers; `builders` small test values
//! ([`session_name`], [`registry_entry`], [`hook_record`], [`session_row`]); [`fixture`] the
//! path of a synthetic fixture file.

mod builders;
mod fake_home;
mod fake_processes;
mod private_server;
mod stand_in;
mod temp_dir;

use std::path::{Path, PathBuf};

pub use builders::{hook_record, registry_entry, session_name, session_row};
pub use fake_home::{FakeHome, PROJECT_DIR};
pub use fake_processes::{FakeProcesses, started_at};
pub use private_server::PrivateServer;
pub use stand_in::{Run, StandIn, all_gone};
pub use temp_dir::{TempDir, names};

/// The path of `rel` inside this crate's synthetic fixtures (`crates/core/tests/fixtures`),
/// e.g. `fixture("registry")`. Fixed at compile time, so it works from any crate's tests.
pub fn fixture(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(rel)
}

#[cfg(test)]
mod tests;
