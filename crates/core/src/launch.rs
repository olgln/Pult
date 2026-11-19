//! Opening a session: what a click on a row does, and carrying it out. This is the only place
//! in Pult that starts `claude`.
//!
//! The rule: **never a second copy.** There must never be two `claude` processes for one
//! conversation, so nothing is started unless every source agrees that nothing runs it, and
//! the decision is taken again right before starting. Anything uncertain starts nothing.
//!
//! The decision is pure: `decision` ([`open_action`], [`recheck`]), `id` (which session ids
//! are plain) and `argv` (the `claude` argument vectors). Carrying it out: `launcher`
//! ([`Launcher`], the steps in order), `guard` (the startup window, before the registry knows
//! a new process), `create` (the new owned tmux session) and `opened` (the answer, [`Opened`]).
//! `locate` finds the `claude` program.
//!
//! `pult attach <target>`: `target` reads the word ([`AttachTarget`]) and resolves an id
//! prefix, `hint` builds the command for a row ([`attach_hint`]) and `by_target` opens it
//! ([`Launcher::open_target`]).

mod argv;
mod by_target;
mod create;
mod decision;
mod guard;
mod hint;
mod id;
mod launcher;
mod locate;
mod opened;
mod target;

pub use argv::{new_session_argv, start_argv};
pub use decision::{ElsewhereReason, OpenAction, open_action, recheck};
pub use hint::attach_hint;
pub use id::{MAX_ID_LEN, is_valid_id};
pub use launcher::Launcher;
pub use locate::{DEFAULT_PROGRAM, claude_candidates, locate_claude};
pub use opened::{CLAUDE_NOT_FOUND, Opened};
pub use target::{AttachTarget, MIN_PREFIX_LEN, TargetError, resolve_conversation};

#[cfg(test)]
mod tests;
