//! The status record the `pult hook` handler keeps for each conversation.
//!
//! Claude Code runs the handler once per hook event with a JSON object on stdin. The
//! handler parses it ([`HookInput`]), applies it to the conversation's previous record
//! ([`apply`]) and stores the result ([`HookState`] with its [`HookStatus`]). Only short,
//! secret-poor facts are kept: the tool's name and a [`detail`] such as the command or the
//! file path, never prompts, messages, file contents or tool results.
//!
//! - `input`: the hook's stdin, parsed leniently.
//! - `detail`: the short description of a tool call.
//! - `record`: the stored record and its JSON form.
//! - `reduce`: how one event changes the record.
//! - [`store`]: the folder of records: reading, atomic writing, the handler's whole job
//!   ([`store::record`]) and removing old records ([`store::cleanup`]).
//! - `seen`: which finished turns the user has already looked at ([`Seen`]).

mod detail;
mod input;
mod record;
mod reduce;
mod seen;
pub mod store;

pub use detail::detail;
pub use input::HookInput;
pub use record::{HookState, HookStatus};
pub use reduce::{Env, apply};
pub use seen::Seen;

#[cfg(test)]
mod tests;
