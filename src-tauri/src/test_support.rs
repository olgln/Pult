//! Helpers shared by the app's tests.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::pty::PtyEvent;

/// Sleeps 10 ms; false once `deadline` has passed.
fn wait_a_little(deadline: Instant) -> bool {
    std::thread::sleep(Duration::from_millis(10));
    Instant::now() < deadline
}

/// A sink that records every event; `text()` is all output so far.
#[derive(Clone, Default)]
pub struct Recorder(Arc<Mutex<Vec<PtyEvent>>>);

impl Recorder {
    pub fn sink(&self) -> impl FnMut(PtyEvent) + Send + 'static {
        let events = self.0.clone();
        move |e| events.lock().unwrap().push(e)
    }

    pub fn text(&self) -> String {
        let events = self.0.lock().unwrap();
        let bytes: Vec<u8> = events
            .iter()
            .filter_map(|e| match e {
                PtyEvent::Data(d) => Some(d.clone()),
                PtyEvent::Exit => None,
            })
            .flatten()
            .collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    pub fn exited(&self) -> bool {
        self.0.lock().unwrap().last() == Some(&PtyEvent::Exit)
    }

    pub fn wait_for(&self, what: impl Fn(&Recorder) -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        std::iter::repeat_with(|| what(self) || !wait_a_little(deadline)).any(|done| done)
            && what(self)
    }
}
