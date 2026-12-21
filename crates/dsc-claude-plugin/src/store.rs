//! Claude's plugin store: the files under its config directory where it
//! records the plugins and marketplaces it has installed. Reading one costs
//! nothing next to starting `claude`, whose listing reads the same files, but
//! their format is Claude's own and undocumented, so anything this crate
//! doesn't recognise there is `Unreadable` and the caller asks `claude`.

use std::path::{Path, PathBuf};

/// What a store file says about one entry.
#[derive(Debug, PartialEq, Eq)]
pub enum Recorded<T> {
    /// The file was read, and says this.
    Read(T),
    /// The file is missing, isn't JSON, or isn't in a shape this crate knows.
    Unreadable,
}

/// The directory Claude keeps its plugin store in: `plugins` under
/// `CLAUDE_CONFIG_DIR` where that's set and not empty, else under
/// `~/.claude`.
#[must_use]
pub fn plugins_dir(config_dir: Option<&Path>, home: &Path) -> PathBuf {
    config_dir
        .filter(|dir| !dir.as_os_str().is_empty())
        .map_or_else(|| home.join(".claude"), Path::to_path_buf)
        .join("plugins")
}

/// The contents of `file` in this user's plugin store, or `None` when it
/// can't be read, which leaves the caller to ask `claude`.
#[must_use]
pub fn contents(file: &str) -> Option<String> {
    let config_dir = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from);
    let home = std::env::home_dir()?;
    std::fs::read_to_string(plugins_dir(config_dir.as_deref(), &home).join(file)).ok()
}

#[cfg(test)]
mod tests {
    use super::plugins_dir;
    use std::path::Path;

    #[test]
    fn keeps_the_store_under_the_home_claude_directory() {
        assert_eq!(
            plugins_dir(None, Path::new("/home/me")),
            Path::new("/home/me/.claude/plugins")
        );
    }

    /* Claude reads an empty CLAUDE_CONFIG_DIR as unset. */
    #[test]
    fn keeps_the_store_under_the_home_claude_directory_for_an_empty_config_directory() {
        assert_eq!(
            plugins_dir(Some(Path::new("")), Path::new("/home/me")),
            Path::new("/home/me/.claude/plugins")
        );
    }

    #[test]
    fn keeps_the_store_under_the_config_directory_where_one_is_set() {
        assert_eq!(
            plugins_dir(Some(Path::new("/conf")), Path::new("/home/me")),
            Path::new("/conf/plugins")
        );
    }
}
