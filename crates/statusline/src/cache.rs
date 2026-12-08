//! A few seconds' memo of the git status, keyed by the cwd, so a render on a
//! warm cache starts no process at all.

use crate::git::Status;
use serde::{Deserialize, Serialize};

/// How long a cached status stays fresh, in seconds.
pub const MAX_AGE: u64 = 5;

/// Longest escaped key kept whole, leaving room in a 255-byte file name for
/// the prefix.
const MAX_KEY: usize = 200;

/// A file name for `cwd`, escaped reversibly rather than hashed: `_` doubles
/// first, so the escapes after it can't collide with a name that held one.
/// A key too long for a file name keeps its head and ends in a hash of the
/// whole, so deep cwds still cache and still stay apart.
#[must_use]
pub fn key(cwd: &str) -> String {
    use std::hash::{Hash, Hasher};
    let escaped = cwd
        .replace('_', "__")
        .replace('/', "_s")
        .replace('\\', "_b")
        .replace(':', "_c");
    if escaped.len() <= MAX_KEY {
        return escaped;
    }
    let mut hasher = std::hash::DefaultHasher::new();
    escaped.hash(&mut hasher);
    let mut head = MAX_KEY - 17;
    while !escaped.is_char_boundary(head) {
        head -= 1;
    }
    format!("{}-{:016x}", &escaped[..head], hasher.finish())
}

/// The cache file's name in the temp directory for `cwd`.
#[must_use]
pub fn file_name(cwd: &str) -> String {
    format!("statusline-git-{}", key(cwd))
}

/// A cache entry: when it was written, and the status, or `None` for a cwd
/// outside git.
#[derive(Serialize, Deserialize)]
struct Entry {
    written: u64,
    status: Option<Status>,
}

/// A cache entry written at `now`.
#[must_use]
pub fn encode(now: u64, status: Option<&Status>) -> String {
    serde_json::to_string(&Entry {
        written: now,
        status: status.cloned(),
    })
    .unwrap_or_default()
}

/// The status in a cache entry, if it was written within `MAX_AGE` of `now`.
/// The outer `Option` is whether the entry is fresh; the inner one whether
/// the cwd was in a repository. An entry that doesn't parse, such as one in
/// the bash script's format, is a miss.
#[must_use]
pub fn decode(entry: &str, now: u64) -> Option<Option<Status>> {
    let entry: Entry = serde_json::from_str(entry).ok()?;
    (now.saturating_sub(entry.written) <= MAX_AGE).then_some(entry.status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::{Counts, Operation};

    #[test]
    fn escapes_a_cwd_reversibly_into_a_file_name() {
        assert_eq!(key("/a_b/c"), "_sa__b_sc");
    }

    #[test]
    fn escapes_a_windows_cwd_into_a_file_name() {
        assert_eq!(key(r"C:\a"), "C_c_ba");
    }

    /* Each `/` escapes to two characters and each `_` doubles, so a deep cwd
     * can outgrow the 255 bytes a file name may hold. */
    #[test]
    fn keeps_the_key_for_a_deep_cwd_within_a_file_name() {
        let deep = "/very_deep_dir".repeat(30);

        assert!(file_name(&deep).len() <= 255, "{}", file_name(&deep));
    }

    #[test]
    fn keeps_the_keys_for_two_deep_cwds_apart() {
        let deep = "/very_deep_dir".repeat(30);

        assert_ne!(key(&format!("{deep}/a")), key(&format!("{deep}/b")),);
    }

    fn status() -> Status {
        Status {
            counts: Counts {
                branch: "main".into(),
                staged: 1,
                modified: 2,
                untracked: 3,
                ahead: 4,
                behind: 5,
                stash: 6,
            },
            operation: Some(Operation::Rebase {
                step: "2".into(),
                total: "5".into(),
            }),
            is_linked_worktree: true,
        }
    }

    #[test]
    fn reads_back_a_fresh_entry() {
        let entry = encode(100, Some(&status()));

        assert_eq!(decode(&entry, 100 + MAX_AGE), Some(Some(status())));
    }

    #[test]
    fn reads_back_a_fresh_entry_for_a_cwd_outside_git() {
        let entry = encode(100, None);

        assert_eq!(decode(&entry, 100), Some(None));
    }

    #[test]
    fn ignores_a_stale_entry() {
        let entry = encode(100, Some(&status()));

        assert_eq!(decode(&entry, 101 + MAX_AGE), None);
    }

    #[test]
    fn ignores_an_entry_that_is_not_json() {
        assert_eq!(decode("garbage\n", 100), None);
    }

    #[test]
    fn ignores_an_entry_in_the_bash_scripts_format() {
        assert_eq!(decode("100|main|0|0|0|0|0||||0|0\n", 100), None);
    }

    #[test]
    fn ignores_an_entry_missing_fields() {
        assert_eq!(
            decode(
                r#"{"written":100,"status":{"counts":{"branch":"main"},"operation":null,"is_linked_worktree":false}}"#,
                100
            ),
            None,
        );
    }
}
