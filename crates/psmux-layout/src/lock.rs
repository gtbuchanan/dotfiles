//! One snapshot at a time per layout.
//!
//! A caller that finds the lock held leaves a request and returns, and the
//! holder takes one more snapshot before letting go, so a pile-up costs at
//! most two back to back. Callers file the request before reaching for the
//! lock and the holder checks for one after releasing it, so a racing pair
//! cannot both miss it.
//!
//! The lock file is never deleted: a later caller would lock a new file
//! while an earlier one still held the old.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Runs `take` for this request and every one filed while it runs, unless
/// another process holds the lock, which then takes them instead.
pub fn serialized(layout: &Path, mut take: impl FnMut()) {
    let pending = beside(layout, ".pending");
    if request(&pending).is_err() {
        return;
    }
    while is_pending(&pending) {
        let Some(_held) = hold(&beside(layout, ".lock")) else {
            return;
        };
        while is_pending(&pending) {
            /* Taking every request filed so far is truncating the file,
             * before the snapshot reads anything they asked it to see. */
            if File::create(&pending).is_err() {
                return;
            }
            take();
        }
    }
}

fn request(pending: &Path) -> std::io::Result<()> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(pending)?
        .write_all(b"1\n")
}

fn is_pending(pending: &Path) -> bool {
    std::fs::metadata(pending).is_ok_and(|metadata| metadata.len() > 0)
}

/// The lock on `path`, held until the file is dropped, or `None` when
/// another holds it or it can't be opened.
#[must_use]
pub fn hold(path: &Path) -> Option<File> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .ok()?;
    file.try_lock().ok()?;
    Some(file)
}

/// `layout` with `suffix` appended to its file name.
#[must_use]
pub fn beside(layout: &Path, suffix: &str) -> PathBuf {
    let mut path = layout.as_os_str().to_owned();
    path.push(suffix);
    PathBuf::from(path)
}

#[cfg(test)]
mod tests {
    use super::{beside, hold, serialized};

    #[test]
    fn holds_a_lock_nothing_else_holds() {
        let sandbox = Sandbox::new();
        assert!(hold(&sandbox.root().join("autosave.lock")).is_some());
    }

    #[test]
    fn refuses_a_lock_already_held() {
        let sandbox = Sandbox::new();
        let path = sandbox.root().join("autosave.lock");
        let _held = hold(&path);
        assert!(hold(&path).is_none());
    }

    #[test]
    fn holds_a_lock_once_its_holder_lets_go() {
        let sandbox = Sandbox::new();
        let path = sandbox.root().join("autosave.lock");
        drop(hold(&path));
        assert!(hold(&path).is_some());
    }
    use gtbuchanan_test_utils::Sandbox;
    use std::fs::File;

    #[test]
    fn takes_the_snapshot_when_nothing_holds_the_lock() {
        let sandbox = Sandbox::new();
        let mut taken = 0;

        serialized(&sandbox.root().join("layout.json"), || taken += 1);

        assert_eq!(taken, 1);
    }

    #[test]
    fn leaves_the_snapshot_to_a_holder() {
        let sandbox = Sandbox::new();
        let layout = sandbox.root().join("layout.json");
        let holder = File::create(beside(&layout, ".lock")).unwrap();
        holder.try_lock().unwrap();
        let mut taken = 0;

        serialized(&layout, || taken += 1);

        assert_eq!(taken, 0);
    }

    #[test]
    fn takes_a_snapshot_requested_during_a_run_after_it() {
        let sandbox = Sandbox::new();
        let layout = sandbox.root().join("layout.json");
        let mut taken = 0;

        serialized(&layout, || {
            taken += 1;
            if taken == 1 {
                serialized(&layout, || unreachable!("the holder takes it"));
            }
        });

        assert_eq!(taken, 2);
    }

    #[test]
    fn takes_one_snapshot_for_a_request_left_behind_and_its_own() {
        let sandbox = Sandbox::new();
        let layout = sandbox.root().join("layout.json");
        let holder = File::create(beside(&layout, ".lock")).unwrap();
        holder.try_lock().unwrap();
        serialized(&layout, || unreachable!("the holder takes it"));
        drop(holder);
        let mut taken = 0;

        serialized(&layout, || taken += 1);

        assert_eq!(taken, 1);
    }
}
