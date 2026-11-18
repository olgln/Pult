//! Test helpers: a private tmux server per test, never the user's.
//!
//! Compiled for this crate's own tests and, through the `testing` feature, for the app's
//! tests. Each [`PrivateServer`] uses its own socket (`-L pult-test-<pid>-<n>`), a config
//! file of its own instead of `~/.tmux.conf` (plain `/bin/sh` as the shell) and a fresh
//! working folder; dropping it kills that server only and removes the folder.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::tmux::{Tmux, locate};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// The config every private test server starts with.
const CONFIG: &str = "set -g default-shell /bin/sh\nset -g history-limit 2000\n";

/// A private tmux server, killed when dropped.
#[derive(Debug)]
pub struct PrivateServer {
    tmux: Tmux,
    dir: PathBuf,
    socket_path: PathBuf,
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
        let dir = std::env::temp_dir().join(&socket);
        std::fs::create_dir_all(&dir).expect("create test folder");
        let config = dir.join("tmux.conf");
        std::fs::write(&config, CONFIG).expect("write test tmux.conf");
        let tmux = Tmux::new(program)
            .with_socket(&socket)
            .expect("valid socket name")
            .with_config(config);
        let socket_path = socket_dir(&dir).join(&socket);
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
        &self.dir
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
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servers_are_private_and_unique() {
        let a = PrivateServer::start();
        let b = PrivateServer::start();
        let (sa, sb) = (a.tmux().socket().unwrap(), b.tmux().socket().unwrap());
        assert!(sa.starts_with("pult-test-"), "{sa}");
        assert_ne!(sa, sb);
        assert!(a.dir().is_dir());
        assert!(a.tmux().list_sessions().unwrap().is_empty());
        assert!(a.socket_path.ends_with(sa));
    }

    #[test]
    fn drop_kills_the_server_and_removes_the_folder() {
        let server = PrivateServer::start();
        let tmux = server.tmux().clone();
        let dir = server.dir().to_path_buf();
        let socket = server.socket_path.clone();
        assert!(
            server
                .query(&["new-session", "-d", "-s", "t", "sleep", "600"])
                .is_empty()
        );
        assert_eq!(
            server.query(&["display-message", "-p", "-t", "=t:", "#{session_name}"]),
            "t"
        );
        assert!(socket.exists(), "{socket:?}");
        drop(server);
        assert!(tmux.list_sessions().unwrap().is_empty());
        assert!(!dir.exists());
        assert!(!socket.exists());
    }

    #[test]
    fn wait_until_gives_up_after_the_timeout() {
        let server = PrivateServer::start();
        assert!(server.wait_until(Duration::from_millis(10), || true));
        let mut calls = 0;
        assert!(!server.wait_until(Duration::from_millis(50), || {
            calls += 1;
            false
        }));
        assert!(calls >= 2);
    }
}
