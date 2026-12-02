//! Which session ids are plain enough to pass to `claude --resume`.

/// Longest session id accepted for `claude --resume`.
pub(super) const MAX_ID_LEN: usize = 64;

/// True for a plain session id: 1..=`MAX_ID_LEN` ASCII letters, digits and `-`, not
/// starting with `-` (so it can never be read as a flag).
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && !id.starts_with('-')
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}
