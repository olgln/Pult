//! The terminal side of the window: real terminals attached to tmux sessions.
//!
//! - `pty`: a command in a pseudo-terminal ([`PtySession`]), its threads, sizes and errors.
//! - `registry`: the open terminals of the window by id ([`Terminals`], in Tauri state).
//! - `attach`: the tmux server and the `tmux attach` command and environment ([`Attach`]).
//! - `open`: attaching a new terminal and logging it ([`open_terminal`]).
//! - `channel`: the output stream to the UI ([`channel_sink`], [`EXIT_MESSAGE`]).
//! - `links`: opening `http`/`https` links from the terminal ([`open_in_browser`]).
//!
//! Nothing here needs a window; the invoke commands in `commands` only call into it.

mod attach;
mod channel;
mod links;
mod open;
mod pty;
mod registry;

pub use attach::Attach;
pub use channel::channel_sink;
pub use links::open_in_browser;
pub use open::open_terminal;
pub use pty::TermSize;
pub use registry::Terminals;

#[cfg(test)]
pub use channel::EXIT_MESSAGE;
#[cfg(test)]
pub use pty::PtyEvent;

#[cfg(test)]
mod tests;
