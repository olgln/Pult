//! The picker's rows: [`Item::NewHere`], then the sessions of the current folder, then every
//! other session, in the order `pult_core::sessions::pick_order` gives (not re-sorted here).

use std::iter;
use std::path::Path;

use pult_core::sessions::{Place, Session, Status, pick_order};

/// One row of the picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// "New session here": a new conversation in the current folder.
    NewHere,
    /// An existing conversation, with what its row shows.
    Session {
        id: String,
        status: Status,
        place: Option<Place>,
        project: String,
        title: String,
        /// When the current status began (or the last activity), ms since the epoch.
        since: u64,
        /// Whether it belongs to the current folder.
        here: bool,
    },
}

impl Item {
    /// The group the row belongs to: 0 for "New session here", 1 for the current folder, 2
    /// for the rest. The picker marks where one group ends.
    pub fn group(&self) -> u8 {
        match self {
            Item::NewHere => 0,
            Item::Session { here: true, .. } => 1,
            Item::Session { here: false, .. } => 2,
        }
    }

    fn session(row: &Session, here: bool) -> Item {
        Item::Session {
            id: row.id.clone(),
            status: row.status,
            place: row.place,
            project: row.project.clone(),
            title: row.title.clone(),
            since: row.since,
            here,
        }
    }
}

/// Every row of the picker for the session list `rows`, seen from the folder `cwd`.
pub fn items(rows: &[Session], cwd: &Path) -> Vec<Item> {
    let order = pick_order(rows, cwd);
    let here = order.here.into_iter().map(|row| Item::session(row, true));
    let others = order
        .others
        .into_iter()
        .map(|row| Item::session(row, false));
    iter::once(Item::NewHere)
        .chain(here)
        .chain(others)
        .collect()
}

#[cfg(test)]
mod tests;
