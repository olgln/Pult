//! Keeps the session list live: watches Claude Code's registry and history folders with
//! `notify` and asks the [`SessionFeed`] for a fresh list when they change.
//!
//! Threads: `notify`'s own (FSEvents on macOS) runs [`Filter::accepts`] on every event and
//! wakes the loop only for files that can change the list; the `session-watch` thread runs
//! [`run`]. After a relevant event it waits for [`Timing::quiet`] without events, but never
//! longer than [`Timing::max_delay`] after the first one, then refreshes once. tmux sessions
//! and dying processes leave no trace in these folders, so the loop also refreshes every
//! [`Timing::tick`] and, on that tick, retries watching folders that were missing. Between
//! wakes the thread is blocked on a channel: no polling, no CPU.
//!
//! Nothing here fails the app: a folder that does not exist yet or a watcher error is
//! logged and retried on the next tick.

use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use pult_core::log::log;
use pult_core::snapshot::Paths;

use crate::sessions::SessionFeed;

/// The delays of the loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    /// Quiet time after the last event before refreshing.
    pub quiet: Duration,
    /// Longest wait after the first event of a burst.
    pub max_delay: Duration,
    /// The slow timer: refresh (and retry missing folders) this long after the last refresh.
    pub tick: Duration,
}

impl Timing {
    pub const DEFAULT: Timing = Timing {
        quiet: Duration::from_millis(250),
        max_delay: Duration::from_secs(1),
        tick: Duration::from_secs(5),
    };
}

/// What wakes the loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wake {
    /// A relevant file changed.
    Changed,
    /// Leave the loop.
    Stop,
}

/// A burst of events: when it started and when the last one came. Pure.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Debounce {
    burst: Option<(Instant, Instant)>,
}

impl Debounce {
    pub fn event(&mut self, now: Instant) {
        let first = self.burst.map_or(now, |(first, _)| first);
        self.burst = Some((first, now));
    }

    /// When the pending burst is due: `quiet` after its last event, at most `max_delay`
    /// after its first; `None` without a burst.
    pub fn deadline(&self, timing: &Timing) -> Option<Instant> {
        self.burst
            .map(|(first, last)| (last + timing.quiet).min(first + timing.max_delay))
    }

    pub fn clear(&mut self) {
        self.burst = None;
    }
}

/// Which work is due at a wake-up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Due {
    /// Take a snapshot.
    pub refresh: bool,
    /// The slow timer fired: retry missing folders too.
    pub tick: bool,
}

/// The debounce plus the slow timer: decides when to wake and what is due then. Pure: every
/// method takes the current time.
#[derive(Debug, Clone, Copy)]
pub struct Schedule {
    timing: Timing,
    debounce: Debounce,
    next_tick: Instant,
}

impl Schedule {
    pub fn new(now: Instant, timing: Timing) -> Self {
        Schedule {
            timing,
            debounce: Debounce::default(),
            next_tick: now + timing.tick,
        }
    }

    pub fn event(&mut self, now: Instant) {
        self.debounce.event(now);
    }

    /// The next time [`Schedule::due`] can return work.
    pub fn next_wake(&self) -> Instant {
        self.debounce
            .deadline(&self.timing)
            .map_or(self.next_tick, |d| d.min(self.next_tick))
    }

    /// The work due at `now`. A refresh ends the pending burst and restarts the slow timer.
    pub fn due(&mut self, now: Instant) -> Due {
        let tick = now >= self.next_tick;
        let burst = self
            .debounce
            .deadline(&self.timing)
            .is_some_and(|d| now >= d);
        let due = Due {
            refresh: tick || burst,
            tick,
        };
        if due.refresh {
            self.debounce.clear();
            self.next_tick = now + self.timing.tick;
        }
        due
    }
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

/// The files that can change the session list, under one root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    /// `<root>/<digits>.json`.
    Registry,
    /// `<root>/<project>/<name>.jsonl`.
    Projects,
}

/// A watched folder: the path it was given as and, once it exists, its real path (FSEvents
/// reports real paths, e.g. `/private/var/...` for `/var/...`).
#[derive(Debug, Clone)]
struct Root {
    layout: Layout,
    dir: PathBuf,
    real: Option<PathBuf>,
}

impl Root {
    fn matches(&self, path: &Path) -> bool {
        let relative = std::iter::once(&self.dir)
            .chain(&self.real)
            .find_map(|root| path.strip_prefix(root).ok());
        let Some(relative) = relative else {
            return false;
        };
        let parts: Vec<&str> = relative
            .components()
            .map(|c| match c {
                Component::Normal(name) => name.to_str(),
                _ => None,
            })
            .collect::<Option<_>>()
            .unwrap_or_default();
        match (self.layout, parts.as_slice()) {
            (Layout::Registry, [name]) => is_registry_name(name),
            (Layout::Projects, [_project, name]) => {
                name.len() > ".jsonl".len() && name.ends_with(".jsonl")
            }
            _ => false,
        }
    }
}

/// `<digits>.json`, the name of a registry entry (not `.key`, not `.json.bak`).
pub fn is_registry_name(name: &str) -> bool {
    name.strip_suffix(".json")
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// Decides, from paths only, whether an event can change the session list.
#[derive(Debug, Clone)]
pub struct Filter {
    roots: [Root; 2],
}

impl Filter {
    pub fn new(paths: &Paths) -> Self {
        let root = |layout, dir: &PathBuf| Root {
            layout,
            dir: dir.clone(),
            real: dir.canonicalize().ok(),
        };
        Filter {
            roots: [
                root(Layout::Registry, &paths.registry_dir),
                root(Layout::Projects, &paths.projects_dir),
            ],
        }
    }

    /// Whether `path` is a registry entry or a top-level transcript.
    pub fn is_relevant(&self, path: &Path) -> bool {
        self.roots.iter().any(|root| root.matches(path))
    }

    /// Whether an event is worth a refresh: a relevant path that was not just read, or a
    /// notice that events were lost.
    pub fn accepts(&self, event: &Event) -> bool {
        if event.need_rescan() {
            return true;
        }
        !matches!(event.kind, EventKind::Access(_))
            && event.paths.iter().any(|p| self.is_relevant(p))
    }

    /// Records the real path of a folder that now exists.
    fn update_real(&mut self, dir: &Path) {
        for root in self.roots.iter_mut().filter(|r| r.dir == dir) {
            root.real = dir.canonicalize().ok();
        }
    }
}

/// The `notify` watcher and which of the two folders it watches.
pub struct FolderWatch {
    watcher: Option<RecommendedWatcher>,
    filter: Arc<Mutex<Filter>>,
    wake: Sender<Wake>,
    /// The folder, how to watch it, whether it is watched now.
    folders: [(PathBuf, RecursiveMode, bool); 2],
}

impl FolderWatch {
    /// Watches what exists now; [`FolderWatch::ensure`] picks up the rest later.
    pub fn new(paths: &Paths, wake: Sender<Wake>) -> Self {
        let mut watch = FolderWatch {
            watcher: None,
            filter: Arc::new(Mutex::new(Filter::new(paths))),
            wake,
            folders: [
                (
                    paths.registry_dir.clone(),
                    RecursiveMode::NonRecursive,
                    false,
                ),
                (paths.projects_dir.clone(), RecursiveMode::Recursive, false),
            ],
        };
        watch.ensure();
        watch
    }

    /// How many of the two folders are watched.
    pub fn watching(&self) -> usize {
        self.folders.iter().filter(|(_, _, on)| *on).count()
    }

    /// Creates the watcher if needed, watches folders that appeared and drops folders that
    /// disappeared (so a re-created folder is watched again). Errors are logged.
    pub fn ensure(&mut self) {
        if self.watcher.is_none() {
            self.watcher = self.create_watcher();
        }
        let Some(watcher) = self.watcher.as_mut() else {
            return;
        };
        for (dir, mode, on) in &mut self.folders {
            let exists = dir.is_dir();
            if *on && !exists {
                let _ = watcher.unwatch(dir);
                *on = false;
                log(format!("watch: {} is gone; waiting for it", dir.display()));
            } else if !*on && exists {
                lock(&self.filter).update_real(dir);
                match watcher.watch(dir, *mode) {
                    Ok(()) => {
                        *on = true;
                        log(format!("watch: watching {}", dir.display()));
                    }
                    Err(err) => log(format!("watch: cannot watch {}: {err}", dir.display())),
                }
            }
        }
    }

    fn create_watcher(&self) -> Option<RecommendedWatcher> {
        let filter = self.filter.clone();
        let wake = self.wake.clone();
        let handler = move |result: notify::Result<Event>| match result {
            Ok(event) => {
                if lock(&filter).accepts(&event) {
                    let _ = wake.send(Wake::Changed);
                }
            }
            Err(err) => log(format!("watch: watcher error: {err}")),
        };
        notify::recommended_watcher(handler)
            .inspect_err(|err| log(format!("watch: cannot start the file watcher: {err}")))
            .ok()
    }
}

fn lock(filter: &Mutex<Filter>) -> std::sync::MutexGuard<'_, Filter> {
    filter.lock().unwrap_or_else(PoisonError::into_inner)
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
pub fn spawn(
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

/// [`spawn`] for the app: refreshes `feed` and logs the start.
pub fn spawn_for(feed: SessionFeed, timing: Timing) -> Option<WatchHandle> {
    let paths = feed.paths().clone();
    spawn(
        paths,
        timing,
        move || {
            feed.refresh();
        },
        |n| log(format!("watch: started, {n} of 2 folders watched")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::event::{AccessKind, CreateKind, Flag, ModifyKind};

    const T: Timing = Timing {
        quiet: Duration::from_millis(250),
        max_delay: Duration::from_secs(1),
        tick: Duration::from_secs(5),
    };

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn the_default_timing_is_the_documented_one() {
        assert_eq!(Timing::DEFAULT, T);
    }

    #[test]
    fn a_single_event_is_due_after_the_quiet_time() {
        let t0 = Instant::now();
        let mut d = Debounce::default();
        assert_eq!(d.deadline(&T), None);
        d.event(t0);
        assert_eq!(d.deadline(&T), Some(t0 + ms(250)));
        d.event(t0 + ms(100));
        assert_eq!(d.deadline(&T), Some(t0 + ms(350)));
        d.clear();
        assert_eq!(d.deadline(&T), None);
    }

    #[test]
    fn a_steady_stream_of_events_is_due_after_the_max_delay() {
        let t0 = Instant::now();
        let mut d = Debounce::default();
        for i in 0..20 {
            d.event(t0 + ms(i * 100));
        }
        assert_eq!(d.deadline(&T), Some(t0 + ms(1000)));
    }

    #[test]
    fn the_schedule_refreshes_once_per_burst() {
        let t0 = Instant::now();
        let mut s = Schedule::new(t0, T);
        assert_eq!(s.next_wake(), t0 + ms(5000));
        assert_eq!(s.due(t0 + ms(10)), Due::default());

        s.event(t0 + ms(100));
        s.event(t0 + ms(200));
        assert_eq!(s.next_wake(), t0 + ms(450));
        assert_eq!(s.due(t0 + ms(449)), Due::default());
        assert_eq!(
            s.due(t0 + ms(450)),
            Due {
                refresh: true,
                tick: false
            }
        );
        // The burst is over and the slow timer restarted from the refresh.
        assert_eq!(s.due(t0 + ms(460)), Due::default());
        assert_eq!(s.next_wake(), t0 + ms(5450));
    }

    #[test]
    fn the_slow_timer_fires_without_events_and_takes_over_a_pending_burst() {
        let t0 = Instant::now();
        let mut s = Schedule::new(t0, T);
        let tick = Due {
            refresh: true,
            tick: true,
        };
        assert_eq!(s.due(t0 + ms(5000)), tick);
        assert_eq!(s.next_wake(), t0 + ms(10_000));

        s.event(t0 + ms(9900));
        assert_eq!(s.next_wake(), t0 + ms(10_000));
        assert_eq!(s.due(t0 + ms(10_000)), tick);
        assert_eq!(s.next_wake(), t0 + ms(15_000), "the burst was served");
    }

    fn paths(home: &Path) -> Paths {
        Paths::from_home(home)
    }

    #[test]
    fn registry_names_are_digits_dot_json() {
        for good in ["1.json", "4242.json"] {
            assert!(is_registry_name(good), "{good}");
        }
        for bad in [
            ".json",
            "+4250.json",
            "notes.json",
            "4249.json.bak",
            "4242.0123456789abcdef.key",
            "4242.jsonl",
            "4242",
        ] {
            assert!(!is_registry_name(bad), "{bad}");
        }
    }

    #[test]
    fn the_filter_keeps_registry_entries_and_top_level_transcripts() {
        let home = Path::new("/nonexistent/home");
        let f = Filter::new(&paths(home));
        let reg = home.join(".claude/sessions");
        let proj = home.join(".claude/projects");
        assert!(f.is_relevant(&reg.join("4242.json")));
        assert!(f.is_relevant(&proj.join("-tmp-example/abc.jsonl")));

        for irrelevant in [
            reg.clone(),
            reg.join("4242.0123456789abcdef.key"),
            reg.join("notes.json"),
            reg.join("sub/4242.json"),
            proj.clone(),
            proj.join("-tmp-example"),
            proj.join("abc.jsonl"),
            proj.join("-tmp-example/.jsonl"),
            proj.join("-tmp-example/abc.json"),
            proj.join("-tmp-example/abc/subagents/agent-1.jsonl"),
            proj.join("-tmp-example/../x/abc.jsonl"),
            home.join(".claude/settings.json"),
            home.join(".pult/cache/index.json"),
            PathBuf::from("/elsewhere/4242.json"),
        ] {
            assert!(!f.is_relevant(&irrelevant), "{}", irrelevant.display());
        }
    }

    #[test]
    fn the_filter_matches_real_paths_of_existing_folders() {
        let home = crate::test_support::TempHome::empty();
        let p = paths(home.path());
        std::fs::create_dir_all(&p.registry_dir).unwrap();
        let f = Filter::new(&p);
        let real = p.registry_dir.canonicalize().unwrap();
        assert!(f.is_relevant(&real.join("7.json")));
        assert!(f.is_relevant(&p.registry_dir.join("7.json")));
    }

    #[test]
    fn events_are_judged_by_kind_and_paths() {
        let home = Path::new("/nonexistent/home");
        let f = Filter::new(&paths(home));
        let entry = home.join(".claude/sessions/4242.json");
        let key = home.join(".claude/sessions/4242.abc.key");
        let event = |kind| Event::new(kind);

        assert!(f.accepts(&event(EventKind::Create(CreateKind::File)).add_path(entry.clone())));
        assert!(
            f.accepts(
                &event(EventKind::Modify(ModifyKind::Any))
                    .add_path(key.clone())
                    .add_path(entry.clone())
            )
        );
        assert!(!f.accepts(&event(EventKind::Modify(ModifyKind::Any)).add_path(key.clone())));
        assert!(!f.accepts(&event(EventKind::Access(AccessKind::Any)).add_path(entry)));
        assert!(!f.accepts(&event(EventKind::Any)));
        assert!(f.accepts(&event(EventKind::Other).set_flag(Flag::Rescan)));
    }

    #[test]
    fn the_loop_debounces_ticks_and_stops() {
        let timing = Timing {
            quiet: ms(20),
            max_delay: ms(200),
            tick: ms(150),
        };
        let (tx, rx) = mpsc::channel();
        let refreshes = Arc::new(Mutex::new(Vec::new()));
        let seen = refreshes.clone();
        let started = Instant::now();
        let thread = std::thread::spawn(move || {
            let ticks = std::cell::Cell::new(0);
            run(
                &rx,
                timing,
                Instant::now,
                || ticks.set(ticks.get() + 1),
                || seen.lock().unwrap().push(ticks.get()),
            );
            ticks.get()
        });
        for _ in 0..5 {
            tx.send(Wake::Changed).unwrap();
        }
        // One refresh for the burst (no tick yet), then the slow timer's.
        let deadline = started + Duration::from_secs(1);
        while refreshes.lock().unwrap().len() < 2 && Instant::now() < deadline {
            std::thread::sleep(ms(5));
        }
        tx.send(Wake::Stop).unwrap();
        let ticks = thread.join().unwrap();
        let refreshes = refreshes.lock().unwrap().clone();
        assert_eq!(refreshes[..2], [0, 1], "burst first, then the tick");
        assert!(ticks >= 1);
    }

    #[test]
    fn the_loop_ends_when_every_sender_is_gone() {
        let (tx, rx) = mpsc::channel::<Wake>();
        drop(tx);
        run(&rx, T, Instant::now, || {}, || panic!("no refresh"));
    }

    #[test]
    fn missing_folders_are_picked_up_later_and_dropped_when_gone() {
        let home = crate::test_support::TempHome::empty();
        let p = paths(home.path());
        let (tx, rx) = mpsc::channel();
        let mut watch = FolderWatch::new(&p, tx);
        assert_eq!(watch.watching(), 0);

        std::fs::create_dir_all(&p.registry_dir).unwrap();
        watch.ensure();
        assert_eq!(watch.watching(), 1);
        std::fs::create_dir_all(&p.projects_dir).unwrap();
        watch.ensure();
        assert_eq!(watch.watching(), 2);
        watch.ensure();
        assert_eq!(watch.watching(), 2);

        std::fs::write(p.registry_dir.join("9.json"), "{}").unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(Wake::Changed));

        std::fs::remove_dir_all(&p.registry_dir).unwrap();
        watch.ensure();
        assert_eq!(watch.watching(), 1);
    }
}
