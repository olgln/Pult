//! Tests of the terminal side, one file per module (`pty` has its own, next to it), plus
//! `pty_tmux`: a PTY attached to a real, private tmux server.

mod attach;
mod channel;
mod links;
mod pty_tmux;
mod registry;
