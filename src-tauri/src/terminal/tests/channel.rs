//! The output stream: raw bytes, then the exit message.

use super::super::channel_sink;
use super::super::pty::PtyEvent;
use crate::test_support::{exited, output, recording_channel};

#[test]
fn the_sink_sends_raw_bytes_then_the_exit_message() {
    let (channel, messages) = recording_channel();
    let mut sink = channel_sink(channel);
    sink(PtyEvent::Data(b"abc".to_vec()));
    sink(PtyEvent::Exit);
    assert_eq!(output(&messages), "abc");
    assert!(exited(&messages));
}
