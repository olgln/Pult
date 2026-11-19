//! A stand-in tmux program for tests, which have no terminal to attach: it records every
//! `attach-session` and `switch-client` call (its arguments and `$TMUX`) and exits with a
//! chosen code. Any other call goes to the real tmux of a private test server, or exits with
//! 99 when there is none. Never the user's tmux server.

use std::fs;
use std::path::{Path, PathBuf};

use pult_core::testing::{PrivateServer, TempDir};
use pult_core::tmux::Tmux;

/// One recorded attach or switch call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// The arguments, without the program.
    pub args: Vec<String>,
    /// `$TMUX` as the call saw it; `None` when it was not set.
    pub tmux_env: Option<String>,
}

/// The stand-in program in a temp folder, removed when dropped.
pub struct FakeTmux {
    dir: TempDir,
}

impl FakeTmux {
    /// Records attach and switch calls and exits with `code`; other calls exit with 99.
    pub fn exiting(code: u8) -> Self {
        FakeTmux::install(code, None)
    }

    /// Records attach and switch calls (exit 0) and hands every other call to `server`'s
    /// tmux binary.
    pub fn in_front_of(server: &PrivateServer) -> Self {
        FakeTmux::install(0, Some(server.tmux().program()))
    }

    fn install(code: u8, real: Option<&Path>) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let fake = FakeTmux {
            dir: TempDir::new("fake-tmux"),
        };
        let rest = real.map_or("exit 99".to_string(), |real| {
            format!("exec '{}' \"$@\"", real.display())
        });
        let script = format!(
            "#!/bin/sh\ncase \" $* \" in\n*\" attach-session \"*|*\" switch-client \"*)\n  \
             printf '%s\\t' \"$@\" >> '{record}'\n  \
             printf '%s\\n' \"${{TMUX+set:$TMUX}}\" >> '{record}'\n  exit {code} ;;\nesac\n{rest}\n",
            record = fake.record().display()
        );
        fs::write(fake.program(), script).unwrap();
        fs::set_permissions(fake.program(), fs::Permissions::from_mode(0o755)).unwrap();
        fake
    }

    pub fn program(&self) -> PathBuf {
        self.dir.path().join("tmux")
    }

    fn record(&self) -> PathBuf {
        self.dir.path().join("calls")
    }

    /// A handle on this program, on the default server (only for [`FakeTmux::exiting`]).
    pub fn tmux(&self) -> Tmux {
        Tmux::new(self.program())
    }

    /// A handle on this program talking to `server`'s private socket.
    pub fn tmux_on(&self, server: &PrivateServer) -> Tmux {
        let socket = server.tmux().socket().expect("a private socket");
        self.tmux().with_socket(socket).unwrap()
    }

    /// The attach and switch calls so far, in order.
    pub fn calls(&self) -> Vec<Call> {
        let text = fs::read_to_string(self.record()).unwrap_or_default();
        text.lines()
            .map(|line| {
                let mut fields: Vec<String> = line.split('\t').map(String::from).collect();
                let env = fields.pop().unwrap_or_default();
                Call {
                    args: fields,
                    tmux_env: env.strip_prefix("set:").map(String::from),
                }
            })
            .collect()
    }
}
