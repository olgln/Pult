//! Keeps the session list live: watches Claude Code's registry and history folders with
//! `notify` and asks the [`SessionFeed`] for a fresh list when they change.
//!
//! Threads: `notify`'s own (FSEvents on macOS) runs `Filter::accepts` (`filter`) on every
//! event and wakes the loop only for files that can change the list; the `session-watch`
//! thread runs [`run`]. After a relevant event it waits for [`Timing::quiet`] without
//! events, but never longer than [`Timing::max_delay`] after the first one, then refreshes
//! once (`debounce`). tmux sessions and dying processes leave no trace in these folders, so
//! the loop also refreshes every [`Timing::tick`] and, on that tick, retries watching
//! folders that were missing (`folders`). Between wakes the thread is blocked on a channel:
//! no polling, no CPU.
//!
//! Nothing here fails the app: a folder that does not exist yet or a watcher error is
//! logged and retried on the next tick.

mod debounce;
mod filter;
mod folders;

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::Instant;

use pult_core::log::log;
use pult_core::sessions::Paths;

pub use debounce::Timing;

use super::SessionFeed;
use debounce::Schedule;
use folders::FolderWatch;

/// What wakes the loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wake {
    /// A relevant file changed.
    Changed,
    /// Leave the loop.
    Stop,
}

/// Runs until [`Wake::Stop`] or until every sender is gone. `on_tick` runs when the slow
/// timer fires, `refresh` whenever a snapshot is due (after `on_tick` on a tick).
pub fn run(
    wakes: &Receiver<Wake>,
    timing: Timing,
    clock: impl Fn() -> Instant,
    mut on_tick: impl FnMut(),
    mut refresh: impl FnMut(),
) {
    let mut schedule = Schedule::new(clock(), timing);
    loop {
        let wait = schedule.next_wake().saturating_duration_since(clock());
        match wakes.recv_timeout(wait) {
            Ok(Wake::Changed) => schedule.event(clock()),
            Ok(Wake::Stop) | Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }
        let due = schedule.due(clock());
        if due.tick {
            on_tick();
        }
        if due.refresh {
            refresh();
        }
    }
}

/// The running `session-watch` thread.
pub struct WatchHandle {
    wake: Sender<Wake>,
    thread: JoinHandle<()>,
}

impl WatchHandle {
    /// Stops the loop and waits for the thread.
    pub fn stop(self) {
        let _ = self.wake.send(Wake::Stop);
        let _ = self.thread.join();
    }
}

/// Starts watching `paths` on a background thread and returns at once. `on_ready` gets the
/// number of folders watched once the watch is set up; `refresh` runs whenever a snapshot
/// is due. `None` (logged) when the thread cannot be started.
pub fn spawn_watch(
    paths: Paths,
    timing: Timing,
    mut refresh: impl FnMut() + Send + 'static,
    on_ready: impl FnOnce(usize) + Send + 'static,
) -> Option<WatchHandle> {
    let (wake, wakes) = mpsc::channel();
    let sender = wake.clone();
    let thread = std::thread::Builder::new()
        .name("session-watch".into())
        .spawn(move || {
            let mut folders = FolderWatch::new(&paths, sender);
            on_ready(folders.watching());
            run(
                &wakes,
                timing,
                Instant::now,
                || folders.ensure(),
                &mut refresh,
            );
        })
        .inspect_err(|err| log(format!("watch: cannot start the watch thread: {err}")))
        .ok()?;
    Some(WatchHandle { wake, thread })
}

/// [`spawn_watch`] for the app: refreshes `feed` and logs the start.
pub fn watch_feed(feed: SessionFeed, timing: Timing) -> Option<WatchHandle> {
    let paths = feed.paths().clone();
    spawn_watch(
        paths,
        timing,
        move || {
            feed.refresh();
        },
        |n| log(format!("watch: started, {n} of 2 folders watched")),
    )
}

#[cfg(test)]
mod tests;
