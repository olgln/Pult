//! Tests of the tmux side, one file per module, plus `server` against a real, private tmux
//! server (see `crate::testing`).

use super::*;
use crate::testing::session_name as name;

mod client;
mod create;
mod list;
mod name;
mod server;
