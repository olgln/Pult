//! Recorders for the terminal side: what a PTY sink got, and what a terminal channel sent.

use std::sync::{Arc, Mutex};

use tauri::ipc::{Channel, InvokeResponseBody};

use super::wait_until;
use crate::terminal::{EXIT_MESSAGE, PtyEvent};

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

    /// Waits up to 5 s for `what` to hold.
    pub fn wait_for(&self, what: impl Fn(&Recorder) -> bool) -> bool {
        wait_until(|| what(self))
    }
}

/// Every message a terminal channel received.
pub type Messages = Arc<Mutex<Vec<InvokeResponseBody>>>;

/// A channel that records what it is sent, as the UI's `onData` would receive it.
pub fn recording_channel() -> (Channel<InvokeResponseBody>, Messages) {
    let messages: Messages = Arc::default();
    let sink = messages.clone();
    let channel = Channel::new(move |body| {
        sink.lock().unwrap().push(body);
        Ok(())
    });
    (channel, messages)
}

/// All raw output a channel received, as text.
pub fn output(messages: &Messages) -> String {
    let bytes: Vec<u8> = messages
        .lock()
        .unwrap()
        .iter()
        .filter_map(|m| match m {
            InvokeResponseBody::Raw(b) => Some(b.clone()),
            InvokeResponseBody::Json(_) => None,
        })
        .flatten()
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Whether the last message was the exit message.
pub fn exited(messages: &Messages) -> bool {
    matches!(
        messages.lock().unwrap().last(),
        Some(InvokeResponseBody::Json(j)) if j == EXIT_MESSAGE
    )
}
