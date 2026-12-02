//! `app_version`.

use super::super::app::app_version;

#[test]
fn app_version_comes_from_core() {
    assert_eq!(app_version(), pult_core::version());
}
