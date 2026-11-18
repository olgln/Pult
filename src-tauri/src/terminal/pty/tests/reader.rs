//! The output side: coalescing chunks into batches, and the read loop's end conditions.

use std::io::{ErrorKind, Read};
use std::sync::mpsc;
use std::time::Duration;

use super::super::reader::{COALESCE, Coalesce, forward, read_all};

#[test]
fn forward_merges_close_chunks() {
    let (tx, rx) = mpsc::channel();
    for chunk in [b"ab".to_vec(), b"cd".to_vec(), b"ef".to_vec()] {
        tx.send(chunk).unwrap();
    }
    drop(tx);
    let mut batches = Vec::new();
    forward(&rx, COALESCE, |b| batches.push(b));
    assert_eq!(batches, [b"abcdef".to_vec()]);
}

#[test]
fn forward_splits_at_the_size_limit_and_after_a_gap() {
    let policy = Coalesce {
        gap: Duration::from_millis(5),
        max_delay: Duration::from_secs(1),
        max_bytes: 4,
    };
    let (tx, rx) = mpsc::channel();
    let feeder = std::thread::spawn(move || {
        for chunk in [b"abc".to_vec(), b"de".to_vec(), b"f".to_vec()] {
            tx.send(chunk).unwrap();
        }
        std::thread::sleep(Duration::from_millis(60));
        tx.send(b"g".to_vec()).unwrap();
    });
    let mut batches = Vec::new();
    forward(&rx, policy, |b| batches.push(b));
    feeder.join().unwrap();
    // "abc"+"de" reaches 4 bytes; "f" waits alone until the gap; "g" comes later.
    assert_eq!(batches, [b"abcde".to_vec(), b"f".to_vec(), b"g".to_vec()]);
}

#[test]
fn forward_stops_waiting_at_the_deadline() {
    let policy = Coalesce {
        gap: Duration::from_millis(50),
        max_delay: Duration::from_millis(20),
        max_bytes: 1024,
    };
    let (tx, rx) = mpsc::channel();
    let feeder = std::thread::spawn(move || {
        // Keeps sending faster than the gap, longer than the deadline.
        for _ in 0..10 {
            tx.send(b"x".to_vec()).unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
    });
    let mut batches = Vec::new();
    forward(&rx, policy, |b| batches.push(b));
    feeder.join().unwrap();
    assert!(batches.len() >= 2, "{batches:?}");
    assert_eq!(batches.concat(), vec![b'x'; 10]);
}

/// A reader that is interrupted once, then fails.
struct Flaky(u8);

impl Read for Flaky {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.0 += 1;
        match self.0 {
            1 => Err(ErrorKind::Interrupted.into()),
            2 => {
                buf[0] = b'z';
                Ok(1)
            }
            _ => Err(ErrorKind::Other.into()),
        }
    }
}

#[test]
fn read_all_retries_interrupts_and_stops_on_errors() {
    let (tx, rx) = mpsc::channel();
    read_all(Box::new(Flaky(0)), &tx);
    assert_eq!(rx.try_recv(), Ok(b"z".to_vec()));
    // A closed channel stops the reader too.
    drop(rx);
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    drop(rx);
    read_all(Box::new(&b"data"[..]), &tx);
}
