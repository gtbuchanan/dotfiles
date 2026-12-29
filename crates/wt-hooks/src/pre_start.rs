//! What `wt-hooks pre-start` carries into a fresh worktree.

use std::path::{Path, PathBuf};

/// The untracked per-checkout files to mirror, from `git ls-files --others
/// --ignored --directory` output: `*.local`, `*.local.*` and `*.user`, in any case. A
/// collapsed ignored directory ends in `/` and never matches.
#[must_use]
pub fn mirrored(listing: &str) -> Vec<&str> {
    listing.lines().filter(|path| per_checkout(path)).collect()
}

/// Whether the file `path` names ends in a `.local` or `.user` segment, with
/// at most one more extension-like part after it.
fn per_checkout(path: &str) -> bool {
    /* In any case: .NET names its environment files `appsettings.Local.json`. */
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    [".local", ".user"].iter().any(|segment| {
        name.match_indices(segment)
            .any(|(at, _)| matches!(name[at + segment.len()..].chars().next(), None | Some('.')))
    })
}

/// Visual Studio's per-solution user state under `primary`'s `.vs/`, relative
/// to `primary`: IIS Express bindings that `.local` files reference, and each
/// version's `.suo`. The caches beside them are left for VS to regenerate.
#[must_use]
pub fn visual_studio_state(primary: &Path) -> Vec<PathBuf> {
    subdirectories(&primary.join(".vs"))
        .flat_map(|solution| {
            let solution = Path::new(".vs").join(solution);
            let suos: Vec<PathBuf> = subdirectories(&primary.join(&solution))
                .filter(|version| version.to_string_lossy().starts_with('v'))
                .map(|version| solution.join(version).join(".suo"))
                .collect();
            std::iter::once(solution.join("config/applicationhost.config")).chain(suos)
        })
        .filter(|relative| primary.join(relative).is_file())
        .collect()
}

/// The names of the directories in `dir`, or none when it can't be read.
fn subdirectories(dir: &Path) -> impl Iterator<Item = std::ffi::OsString> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name())
}

#[cfg(test)]
mod tests {
    use super::{mirrored, visual_studio_state};
    use gtbuchanan_test_utils::Sandbox;
    use std::path::PathBuf;

    const NO_FILES: [&str; 0] = [];
    const NO_PATHS: [PathBuf; 0] = [];

    fn touch(sandbox: &Sandbox, relative: &str) {
        let path = sandbox.root().join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "").unwrap();
    }

    // --- mirrored ---------------------------------------------------------

    #[test]
    fn mirrors_a_local_file() {
        assert_eq!(mirrored(".env.local\n"), [".env.local"]);
    }

    #[test]
    fn mirrors_a_local_file_with_an_extension() {
        assert_eq!(mirrored("mise.local.toml\n"), ["mise.local.toml"]);
    }

    #[test]
    fn mirrors_a_user_file() {
        assert_eq!(mirrored("src/App.csproj.user\n"), ["src/App.csproj.user"]);
    }

    #[test]
    fn mirrors_a_local_file_in_a_subdirectory() {
        assert_eq!(
            mirrored("src/api/appsettings.local.json\n"),
            ["src/api/appsettings.local.json"]
        );
    }

    #[test]
    fn mirrors_a_capitalized_local_file() {
        assert_eq!(
            mirrored("appsettings.Local.json\n"),
            ["appsettings.Local.json"]
        );
    }

    #[test]
    fn mirrors_a_capitalized_user_file() {
        assert_eq!(mirrored("App.csproj.User\n"), ["App.csproj.User"]);
    }

    #[test]
    fn skips_a_collapsed_directory() {
        assert_eq!(mirrored("cache.local/\n"), NO_FILES);
    }

    #[test]
    fn skips_a_file_under_a_local_directory() {
        assert_eq!(mirrored("cache.local/data.json\n"), NO_FILES);
    }

    #[test]
    fn skips_a_name_that_only_starts_with_local() {
        assert_eq!(mirrored("app.localhost\n"), NO_FILES);
    }

    #[test]
    fn skips_an_ordinary_ignored_file() {
        assert_eq!(mirrored("dist/index.js\n"), NO_FILES);
    }

    // --- visual_studio_state ----------------------------------------------

    #[test]
    fn finds_the_iis_express_config() {
        let sandbox = Sandbox::new();
        touch(&sandbox, ".vs/App/config/applicationhost.config");
        assert_eq!(
            visual_studio_state(sandbox.root()),
            [PathBuf::from(".vs/App/config/applicationhost.config")]
        );
    }

    #[test]
    fn finds_each_versions_suo() {
        let sandbox = Sandbox::new();
        touch(&sandbox, ".vs/App/v17/.suo");
        touch(&sandbox, ".vs/App/v18/.suo");
        let mut found = visual_studio_state(sandbox.root());
        found.sort();
        assert_eq!(
            found,
            [
                PathBuf::from(".vs/App/v17/.suo"),
                PathBuf::from(".vs/App/v18/.suo")
            ]
        );
    }

    #[test]
    fn leaves_the_caches() {
        let sandbox = Sandbox::new();
        touch(&sandbox, ".vs/App/v17/Browse.VC.db");
        touch(&sandbox, ".vs/App/FileContentIndex/x.vsidx");
        assert_eq!(visual_studio_state(sandbox.root()), NO_PATHS);
    }

    #[test]
    fn finds_nothing_without_a_vs_directory() {
        let sandbox = Sandbox::new();
        assert_eq!(visual_studio_state(sandbox.root()), NO_PATHS);
    }
}
