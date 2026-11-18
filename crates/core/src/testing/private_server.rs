//! A private tmux server per test, never the user's.
//!
//! Each [`PrivateServer`] uses its own socket (`-L pult-test-<pid>-<n>`), a config file of
//! its own instead of `~/.tmux.conf` (plain `/bin/sh` as the shell) and a fresh working
//! folder; dropping it kills that server only and removes the folder.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use super::TempDir;
use crate::tmux::{Tmux, locate};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// The config every private test server starts with.
const CONFIG: &str = "set -g default-shell /bin/sh\nset -g history-limit 2000\n";

/// A private tmux server, killed when dropped.
#[derive(Debug)]
pub struct PrivateServer {
    tmux: Tmux,
    dir: TempDir,
    pub(super) socket_path: PathBuf,
}

impl PrivateServer {
    /// Prepares a new private server. tmux starts it with the first session.
    ///
    /// Panics when tmux is not installed: these tests need a real tmux.
    pub fn start() -> Self {
        let program = locate(std::env::var_os("PATH").as_deref())
            .expect("tmux must be installed to run the tmux tests");
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let socket = format!("pult-test-{}-{n}", std::process::id());
        let dir = TempDir::new("test-server");
        let config = dir.path().join("tmux.conf");
        std::fs::write(&config, CONFIG).expect("write test tmux.conf");
        let tmux = Tmux::new(program)
            .with_socket(&socket)
            .expect("valid socket name")
            .with_config(config);
        let socket_path = socket_dir(dir.path()).join(&socket);
        PrivateServer {
            tmux,
            dir,
            socket_path,
        }
    }

    pub fn tmux(&self) -> &Tmux {
        &self.tmux
    }

    /// A scratch folder that lives as long as the server; a good `cwd` for sessions.
    pub fn dir(&self) -> &Path {
        self.dir.path()
    }

    /// Runs a tmux command on this server and returns its trimmed stdout.
    pub fn query(&self, args: &[&str]) -> String {
        let out = self.tmux.run(args).expect("run tmux");
        String::from_utf8_lossy(&out.stdout).trim_end().to_string()
    }

    /// Polls `check` every 20 ms until it returns true or `timeout` passes.
    pub fn wait_until(&self, timeout: Duration, mut check: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if check() {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// Where tmux puts its sockets: `$TMUX_TMPDIR` (or `/tmp`) + `tmux-<uid>`. The uid is read
/// from a folder this process just created.
fn socket_dir(own_folder: &Path) -> PathBuf {
    use std::os::unix::fs::MetadataExt;
    let base = std::env::var_os("TMUX_TMPDIR").map_or_else(|| PathBuf::from("/tmp"), PathBuf::from);
    let uid = std::fs::metadata(own_folder).map_or(0, |m| m.uid());
    base.join(format!("tmux-{uid}"))
}

impl Drop for PrivateServer {
    fn drop(&mut self) {
        // Only this private socket; a server that never started just reports an error.
        let _ = self.tmux.run(&["kill-server"]);
        // tmux leaves the socket file behind (also when the server exits by itself).
        let _ = std::fs::remove_file(&self.socket_path);
        // The folder goes with `self.dir`, dropped right after this.
    }
}
