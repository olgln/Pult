//! Terminal sizes: both sides between 1 and `MAX_CELLS`.

use super::super::size::MAX_CELLS;
use super::super::{PtyError, TermSize};
use super::size;

#[test]
fn sizes_are_validated() {
    assert_eq!((size(80, 24).cols, size(80, 24).rows), (80, 24));
    assert_eq!(size(80, 24).to_string(), "80x24");
    assert!(TermSize::new(MAX_CELLS, MAX_CELLS).is_ok());
    for (cols, rows) in [(0, 24), (80, 0), (MAX_CELLS + 1, 24), (80, MAX_CELLS + 1)] {
        assert_eq!(
            TermSize::new(cols, rows),
            Err(PtyError::InvalidSize { cols, rows })
        );
    }
}
