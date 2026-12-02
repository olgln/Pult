//! Opening a session: what a click on a row does, and carrying it out. This is the only place
//! in Pult that starts `claude` (a conversation, or `claude rm` for a stopped job).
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
//! "Remove" on a stopped background session: `remove` decides ([`removable_job`]) and runs
//! Claude Code's own `claude rm <job-id>` ([`run_rm`], [`Launcher::remove`]).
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
mod remove;
mod target;

pub use argv::{new_session_argv, start_argv};
pub use decision::{ElsewhereReason, OpenAction, open_action, recheck};
pub use hint::attach_hint;
pub use id::is_valid_id;
pub use launcher::Launcher;
pub use locate::{DEFAULT_PROGRAM, locate_claude};
pub use opened::{CLAUDE_NOT_FOUND, NOT_LISTED, Opened};
pub use remove::{NO_JOB, NOT_A_JOB_ID, NOT_STOPPED, REMOVED, removable_job, run_rm};
pub use target::{AttachTarget, TargetError, resolve_conversation};

#[cfg(test)]
mod tests;
