//! A subscriber that records every session list it gets.

use std::sync::{Arc, Mutex};

use pult_core::sessions::{Session, Status};

use super::wait_until;
use crate::sessions::Subscriber;

/// Every list a subscriber received.
#[derive(Clone, Default)]
pub struct Lists(Arc<Mutex<Vec<Vec<Session>>>>);

impl Lists {
    pub fn len(&self) -> usize {
        self.0.lock().unwrap().len()
    }

    pub fn last(&self) -> Vec<Session> {
        self.0.lock().unwrap().last().cloned().unwrap_or_default()
    }

    /// The session ids of the last list.
    pub fn ids(&self) -> Vec<String> {
        self.last().into_iter().map(|s| s.id).collect()
    }

    /// Row `id` of the last list.
    pub fn row(&self, id: &str) -> Option<Session> {
        self.last().into_iter().find(|s| s.id == id)
    }

    /// The status of row `id` in the last list.
    pub fn status(&self, id: &str) -> Option<Status> {
        self.row(id).map(|s| s.status)
    }

    pub fn push(&self, list: Vec<Session>) {
        self.0.lock().unwrap().push(list);
    }

    /// Waits up to 5 s for `n` lists.
    pub fn wait_for(&self, n: usize) -> bool {
        wait_until(|| self.len() >= n)
    }
}

/// A subscriber that records every list it gets.
pub fn recording_subscriber() -> (Subscriber, Lists) {
    let lists = Lists::default();
    let sink = lists.clone();
    let subscriber: Subscriber = Box::new(move |list: &[Session]| {
        sink.push(list.to_vec());
        true
    });
    (subscriber, lists)
}
