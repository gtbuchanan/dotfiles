//! What `wt-pre-start` carries into a fresh worktree, and whether it trusts
//! the worktree's mise config.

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

/// Whether `worktree` has a mise config at its root, in any shape mise
/// discovers (<https://mise.jdx.dev/configuration.html>). One missed shape
/// fails quietly: the worktree is created, and its setup is skipped later as
/// untrusted.
#[must_use]
pub fn has_mise_config(worktree: &Path) -> bool {
    /* Each `*` matches like a shell glob's: any run of characters, but not a
     * leading dot. */
    const CONFIGS: &[(&str, &str)] = &[
        ("", "mise.toml"),
        ("", "mise.*.toml"),
        ("", ".mise.toml"),
        ("", ".mise.*.toml"),
        ("", ".tool-versions"),
        ("mise", "config.toml"),
        ("mise", "config.*.toml"),
        ("mise/conf.d", "*.toml"),
        (".mise", "config.toml"),
        (".mise", "config.*.toml"),
        (".mise/conf.d", "*.toml"),
        (".config", "mise.toml"),
        (".config", "mise.*.toml"),
        (".config/mise", "config.toml"),
        (".config/mise", "config.*.toml"),
        (".config/mise/conf.d", "*.toml"),
    ];
    CONFIGS.iter().any(|(dir, pattern)| {
        let dir = worktree.join(dir);
        match pattern.split_once('*') {
            None => dir.join(pattern).is_file(),
            Some((prefix, suffix)) => {
                std::fs::read_dir(&dir)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .any(|entry| {
                        let name = entry.file_name();
                        let name = name.to_string_lossy();
                        name.len() >= prefix.len() + suffix.len()
                            && name.starts_with(prefix)
                            && name.ends_with(suffix)
                            && (prefix.starts_with('.') || !name.starts_with('.'))
                            && entry.path().is_file()
                    })
            }
        }
    })
}

/// Whether to trust a worktree's mise config, given whether it `has_config`,
/// its `origin` URL, and `is_fork`, asked only when the rest would trust.
///
/// Only a repository on an owner trusted here qualifies, never a third-party
/// clone, and never a fork's pull request: that checks out content anyone can
/// push while `origin` still names the trusted repository.
pub fn trusts(has_config: bool, origin: &str, is_fork: impl FnOnce() -> bool) -> bool {
    const OWNERS: &[&str] = &["gtbuchanan", "energyworldnet"];
    let ours = OWNERS.iter().any(|owner| {
        [':', '/']
            .iter()
            .any(|separator| origin.contains(&format!("github.com{separator}{owner}/")))
    });
    has_config && ours && !is_fork()
}

/// Whether a pull request is a fork's, from `gh pr view --json
/// isCrossRepository --jq .isCrossRepository` output, or `None` when the
/// lookup failed. Anything but `false` counts as a fork, so a failed lookup
/// leaves the config untrusted.
#[must_use]
pub fn is_fork(lookup: Option<&str>) -> bool {
    lookup.is_none_or(|output| output.trim_end() != "false")
}

#[cfg(test)]
mod tests {
    use super::{has_mise_config, is_fork, mirrored, trusts, visual_studio_state};
    use dotfiles_test_utils::Sandbox;
    use std::path::PathBuf;

    const OURS: &str = "https://github.com/gtbuchanan/example.git";
    const NO_FILES: [&str; 0] = [];
    const NO_PATHS: [PathBuf; 0] = [];

    fn touch(sandbox: &Sandbox, relative: &str) {
        let path = sandbox.root().join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "").unwrap();
    }

    fn config_at(relative: &str) -> bool {
        let sandbox = Sandbox::new();
        touch(&sandbox, relative);
        has_mise_config(sandbox.root())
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

    // --- has_mise_config: every shape mise discovers ----------------------

    #[test]
    fn finds_a_bare_mise_toml() {
        assert!(config_at("mise.toml"));
    }

    #[test]
    fn finds_a_dotted_mise_toml() {
        assert!(config_at(".mise.toml"));
    }

    #[test]
    fn finds_a_local_mise_toml() {
        assert!(config_at("mise.local.toml"));
    }

    #[test]
    fn finds_a_dotted_local_mise_toml() {
        assert!(config_at(".mise.local.toml"));
    }

    #[test]
    fn finds_an_env_specific_mise_toml() {
        assert!(config_at("mise.development.toml"));
    }

    #[test]
    fn finds_an_env_specific_local_mise_toml() {
        assert!(config_at("mise.development.local.toml"));
    }

    #[test]
    fn finds_a_mise_directory_config() {
        assert!(config_at("mise/config.toml"));
    }

    #[test]
    fn finds_an_env_specific_mise_directory_config() {
        assert!(config_at("mise/config.development.toml"));
    }

    #[test]
    fn finds_a_dotted_mise_directory_config() {
        assert!(config_at(".mise/config.toml"));
    }

    #[test]
    fn finds_a_mise_directory_drop_in() {
        assert!(config_at("mise/conf.d/tools.toml"));
    }

    #[test]
    fn finds_a_dotted_mise_directory_drop_in() {
        assert!(config_at(".mise/conf.d/tools.toml"));
    }

    #[test]
    fn finds_a_config_dir_mise_toml() {
        assert!(config_at(".config/mise.toml"));
    }

    #[test]
    fn finds_an_env_specific_config_dir_mise_toml() {
        assert!(config_at(".config/mise.development.toml"));
    }

    #[test]
    fn finds_a_config_dir_mise_config() {
        assert!(config_at(".config/mise/config.toml"));
    }

    #[test]
    fn finds_an_env_specific_config_dir_mise_config() {
        assert!(config_at(".config/mise/config.development.toml"));
    }

    #[test]
    fn finds_a_config_dir_drop_in() {
        assert!(config_at(".config/mise/conf.d/tools.toml"));
    }

    #[test]
    fn finds_a_tool_versions_file() {
        /* It carries no tasks, but a project pinning tools this way and keeping
         * tasks in a drop-in is one `mise run` from a prompt. */
        assert!(config_at(".tool-versions"));
    }

    #[test]
    fn finds_no_config_in_an_empty_worktree() {
        let sandbox = Sandbox::new();
        assert!(!has_mise_config(sandbox.root()));
    }

    #[test]
    fn ignores_a_config_below_the_root() {
        /* Discovery walks up from the working directory, so a fixture's config
         * isn't the worktree's. */
        assert!(!config_at("test/fixtures/mise.toml"));
    }

    #[test]
    fn ignores_a_directory_named_like_a_config() {
        let sandbox = Sandbox::new();
        std::fs::create_dir_all(sandbox.root().join("mise.toml")).unwrap();
        assert!(!has_mise_config(sandbox.root()));
    }

    #[test]
    fn ignores_a_drop_in_that_is_not_toml() {
        assert!(!config_at("mise/conf.d/README.md"));
    }

    // --- trusts -------------------------------------------------------------

    #[test]
    fn trusts_a_config_from_an_owner_trusted_here() {
        assert!(trusts(true, OURS, || false));
    }

    #[test]
    fn trusts_an_ssh_origin() {
        assert!(trusts(
            true,
            "git@github.com:energyworldnet/example.git",
            || false
        ));
    }

    #[test]
    fn withholds_trust_without_a_config() {
        assert!(!trusts(false, OURS, || false));
    }

    #[test]
    fn withholds_trust_from_a_third_party_origin() {
        assert!(!trusts(
            true,
            "https://github.com/someone-else/example.git",
            || false
        ));
    }

    #[test]
    fn withholds_trust_from_an_owner_named_only_in_the_path() {
        assert!(!trusts(
            true,
            "https://example.com/mirror/github.com-gtbuchanan/x.git",
            || false
        ));
    }

    #[test]
    fn withholds_trust_from_a_fork() {
        assert!(!trusts(true, OURS, || true));
    }

    #[test]
    fn asks_about_a_fork_only_for_a_config_otherwise_trusted() {
        let asked = std::cell::Cell::new(false);
        trusts(true, "https://github.com/someone-else/example.git", || {
            asked.set(true);
            false
        });
        assert!(!asked.get());
    }

    // --- is_fork ------------------------------------------------------------

    #[test]
    fn reads_a_same_repository_pull_request() {
        assert!(!is_fork(Some("false\n")));
    }

    #[test]
    fn reads_a_fork_pull_request() {
        assert!(is_fork(Some("true\n")));
    }

    #[test]
    fn counts_a_failed_lookup_as_a_fork() {
        assert!(is_fork(None));
    }

    #[test]
    fn counts_unexpected_output_as_a_fork() {
        assert!(is_fork(Some("")));
    }
}
