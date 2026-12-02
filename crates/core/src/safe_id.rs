//! Conversation ids Pult may use as a file name or as a key in its own files.

/// The longest id accepted, in bytes.
pub(crate) const MAX_ID_BYTES: usize = 128;

/// Whether `id` is 1 to [`MAX_ID_BYTES`] ASCII letters, digits, `-` or `_`: nothing that
/// could leave a folder (`/`, `..`) or confuse a file name.
pub(crate) fn is_safe_id(id: &str) -> bool {
    (1..=MAX_ID_BYTES).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

#[cfg(test)]
mod tests;
