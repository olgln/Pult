//! One module per command; [`crate::run`] picks the handler for a parsed command.

pub mod attach;
pub mod help;
pub mod hook;
pub mod hooks;
pub mod list;
pub mod new;
pub mod pick;
