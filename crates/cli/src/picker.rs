//! The session picker behind `pult pick` (PLAN §5.5): "New session here" first, then the
//! sessions of the current folder, then the rest; arrows move, typing filters, Enter opens.
//!
//! Everything here works over plain `Read`/`Write`, so it is all unit-tested:
//! [`items`] builds the list from `pult_core`'s picker order, [`keys`] decodes what one read
//! from a raw terminal gave, [`state`] is the pure model (filter, selection, viewport),
//! [`render`] draws one frame as ANSI text, [`run`] loops draw-read-decode-apply until a
//! pick or a cancel, [`screen`] is the seam to the terminal ([`screen::Screen`]), and
//! [`terminal`] is the real one, driven by `stty`.
//! Which session may be started, and how, stays with `pult_core`'s launcher.

pub mod items;
pub mod keys;
pub mod render;
pub mod run;
pub mod screen;
pub mod state;
pub mod terminal;
