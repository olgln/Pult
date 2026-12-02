//! Last activity.

use super::*;

#[test]
fn last_activity_is_the_newest_time_of_any_source() {
    let mut e = entry(10, Some(ID_A));
    e.status_updated_at = Some(T0 + 5_000);
    e.updated_at = Some(T0 + 3_000);
    assert_eq!(one(e.clone(), Liveness::Alive, &[]).since, T0 + 5_000);
    e.status_updated_at = Some(T0 - 5_000);
    assert_eq!(one(e.clone(), Liveness::Alive, &[]).since, T0 + 3_000);
    e.updated_at = None;
    assert_eq!(one(e, Liveness::Alive, &[]).since, T0);

    // No time anywhere: the file's modification time.
    let mut h = history(ID_A);
    h.meta.last_timestamp = Some("not a time".to_string());
    assert_eq!(run(&[h], &[], &[])[0].since, 5);
}
