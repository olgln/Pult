//! Tests of the watch loop, one file per module: `debounce` and `filter` are pure, `run`
//! drives the loop with a channel, `folders` uses real folders in a temp home. The
//! end-to-end test with the feed is `sessions/tests/watch.rs`.

use std::time::Duration;

use super::Timing;

mod debounce;
mod filter;
mod folders;
mod run;

/// The documented default delays.
const T: Timing = Timing {
    quiet: Duration::from_millis(250),
    max_delay: Duration::from_secs(1),
    tick: Duration::from_secs(5),
};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}
