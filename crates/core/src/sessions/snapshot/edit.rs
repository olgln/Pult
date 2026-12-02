//! What the user changes from the list: a finished turn seen, a title of their own, the
//! archive. Each call reads its file fresh, changes it and writes it back only when
//! something changed, so the next snapshot shows the change.

use std::io;

use super::Snapshotter;
use crate::hooks::state::Seen;
use crate::safe_id::is_safe_id;
use crate::sessions::labels::Labels;

impl Snapshotter {
    /// Notes that the user looked at conversation `id` at `now_ms`, so a turn that finished
    /// before then shows as idle, not done. Returns whether the seen file changed (it is
    /// written only then).
    pub fn mark_seen(&self, id: &str, now_ms: u64) -> io::Result<bool> {
        let mut seen = Seen::load(&self.paths.seen_file);
        if !seen.mark(id, now_ms) {
            return Ok(false);
        }
        seen.save(&self.paths.seen_file).map(|()| true)
    }

    /// Gives conversation `id` the title `title` in Pult ([`Labels::rename`]: cleaned up and
    /// cut; a blank one removes the user's title). An id Pult would not store is an
    /// `InvalidInput` error; a failing write is the write's error.
    pub fn rename(&self, id: &str, title: &str) -> io::Result<()> {
        self.change_labels(id, |labels| labels.rename(id, title))
    }

    /// Archives conversation `id`, or takes it out of the archive. Errors as
    /// [`Snapshotter::rename`].
    pub fn set_archived(&self, id: &str, archived: bool) -> io::Result<()> {
        self.change_labels(id, |labels| labels.set_archived(id, archived))
    }

    /// Loads the labels, applies `change` and saves them when it reports a change.
    fn change_labels(&self, id: &str, change: impl FnOnce(&mut Labels) -> bool) -> io::Result<()> {
        if !is_safe_id(id) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("not a conversation id: {id:?}"),
            ));
        }
        let file = &self.paths.labels_file;
        let mut labels = Labels::load(file);
        if change(&mut labels) {
            labels.save(file)?;
        }
        Ok(())
    }
}
