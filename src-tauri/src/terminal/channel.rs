//! A terminal's output stream to the UI.
//!
//! Output travels over a Tauri `Channel` as raw bytes (`InvokeResponseBody::Raw`, an
//! `ArrayBuffer` in the UI): no JSON or base64 encoding, and Tauri passes payloads of 1 KiB
//! and more through its binary fetch path. The end of the output is one JSON message,
//! [`EXIT_MESSAGE`].

use tauri::ipc::{Channel, InvokeResponseBody};

use super::pty::PtyEvent;

/// The message that ends a terminal's output stream.
pub const EXIT_MESSAGE: &str = r#"{"exit":true}"#;

/// Forwards PTY events to the UI's channel. A closed channel (window gone) is ignored.
pub fn channel_sink(channel: Channel<InvokeResponseBody>) -> impl FnMut(PtyEvent) + Send + 'static {
    move |event| {
        let body = match event {
            PtyEvent::Data(bytes) => InvokeResponseBody::Raw(bytes),
            PtyEvent::Exit => InvokeResponseBody::Json(EXIT_MESSAGE.to_string()),
        };
        let _ = channel.send(body);
    }
}
