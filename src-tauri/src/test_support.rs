//! Helpers shared by the app's tests; everything generic comes from `pult_core::testing`.
//!
//! `home` is a temporary home with the app's fixtures ([`TempHome`]); `terminal` records
//! what a PTY or a terminal channel produced ([`Recorder`], [`recording_channel`]);
//! `sessions` records the lists a subscriber got ([`recording_subscriber`]).

mod home;
mod sessions;
mod terminal;

use std::time::{Duration, Instant};

pub use home::TempHome;
pub use sessions::{Lists, recording_subscriber};
pub use terminal::{Messages, Recorder, exited, output, recording_channel};

/// Polls `check` every 10 ms until it returns true or 5 s pass; then whether it holds.
pub fn wait_until(mut check: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !check() {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

/// An argument vector from string slices.
pub fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|w| w.to_string()).collect()
}
