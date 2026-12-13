//! What `wt-post-start` sets up in a fresh worktree.

/// Whether mise may act in the worktree, settled before any task lookup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mise {
    /// mise isn't installed: the package-manager fallback is for this case.
    Absent,
    /// The config is readable, or there is none.
    Readable,
    /// A config exists that mise won't read untrusted, in a worktree whose
    /// main checkout nothing has trusted for it to inherit.
    Untrusted,
}

/// The setup to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setup {
    /// Run nothing, and say so: `mise run` trusts the config of any task it
    /// runs, and a package manager's install scripts come from the same
    /// untrusted checkout.
    Refuse,
    /// Run the mise task of this name.
    Task(&'static str),
    /// `pnpm install --frozen-lockfile`.
    Pnpm,
    /// `npm ci`.
    Npm,
    /// The project needs no setup.
    Nothing,
}

/// Whether a pull request is a fork's, from `gh pr view --json
/// isCrossRepository --jq .isCrossRepository` output, or `None` when the
/// lookup failed. Anything but `false` counts as a fork, so a failed lookup
/// runs no setup.
#[must_use]
pub fn is_fork(lookup: Option<&str>) -> bool {
    lookup.is_none_or(|output| output.trim_end() != "false")
}

/// The setup for a worktree whose mise state is `mise`, given which tasks it
/// defines and which files sit at its root.
pub fn plan(mise: Mise, has_task: impl Fn(&str) -> bool, has_file: impl Fn(&str) -> bool) -> Setup {
    if mise == Mise::Untrusted {
        return Setup::Refuse;
    }
    let readable = mise == Mise::Readable;
    /* bootstrap predates mise's built-in `bootstrap` command, whose meaning
     * differs; it stays until projects have moved to prepare. */
    if let Some(task) = ["prepare", "bootstrap"]
        .into_iter()
        .find(|task| readable && has_task(task))
    {
        Setup::Task(task)
    } else if has_file("pnpm-lock.yaml") {
        Setup::Pnpm
    } else if has_file("package-lock.json") {
        Setup::Npm
    } else {
        Setup::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::{Mise, Setup, is_fork, plan};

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

    fn named<'a>(names: &'a [&'a str]) -> impl Fn(&str) -> bool + 'a {
        move |name| names.contains(&name)
    }

    #[test]
    fn runs_the_prepare_task() {
        assert_eq!(
            plan(
                Mise::Readable,
                named(&["prepare"]),
                named(&["pnpm-lock.yaml"])
            ),
            Setup::Task("prepare")
        );
    }

    #[test]
    fn prefers_prepare_over_bootstrap() {
        assert_eq!(
            plan(Mise::Readable, named(&["bootstrap", "prepare"]), named(&[])),
            Setup::Task("prepare")
        );
    }

    #[test]
    fn runs_bootstrap_without_prepare() {
        assert_eq!(
            plan(Mise::Readable, named(&["bootstrap"]), named(&[])),
            Setup::Task("bootstrap")
        );
    }

    #[test]
    fn falls_back_to_pnpm_without_a_task() {
        assert_eq!(
            plan(Mise::Readable, named(&[]), named(&["pnpm-lock.yaml"])),
            Setup::Pnpm
        );
    }

    #[test]
    fn prefers_pnpm_over_npm() {
        assert_eq!(
            plan(
                Mise::Readable,
                named(&[]),
                named(&["package-lock.json", "pnpm-lock.yaml"])
            ),
            Setup::Pnpm
        );
    }

    #[test]
    fn falls_back_to_npm_without_a_pnpm_lockfile() {
        assert_eq!(
            plan(Mise::Readable, named(&[]), named(&["package-lock.json"])),
            Setup::Npm
        );
    }

    #[test]
    fn runs_nothing_without_a_task_or_lockfile() {
        assert_eq!(plan(Mise::Readable, named(&[]), named(&[])), Setup::Nothing);
    }

    #[test]
    fn refuses_an_untrusted_config_with_a_prepare_task() {
        assert_eq!(
            plan(Mise::Untrusted, named(&["prepare"]), named(&[])),
            Setup::Refuse
        );
    }

    #[test]
    fn refuses_an_untrusted_config_with_a_lockfile() {
        assert_eq!(
            plan(Mise::Untrusted, named(&[]), named(&["pnpm-lock.yaml"])),
            Setup::Refuse
        );
    }

    #[test]
    fn falls_back_to_pnpm_without_mise() {
        assert_eq!(
            plan(Mise::Absent, named(&[]), named(&["pnpm-lock.yaml"])),
            Setup::Pnpm
        );
    }

    #[test]
    fn asks_for_no_task_without_mise() {
        let asked = std::cell::Cell::new(false);
        plan(
            Mise::Absent,
            |_| {
                asked.set(true);
                true
            },
            named(&[]),
        );
        assert!(!asked.get());
    }
}
