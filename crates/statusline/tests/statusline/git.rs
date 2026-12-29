//! The git segment, against a throwaway repository per test, which also
//! gives each a cold cache, since the cache is keyed by the cwd.

use crate::support::{
    ICON_BRANCH, ICON_MERGE, ICON_MODIFIED, ICON_REBASE, ICON_STAGED, ICON_STASH, git, git_segment,
    make_repo, payload, render_in, run, visible,
};
use gtbuchanan_test_utils::Sandbox;

#[test]
fn a_clean_branch_shows_only_its_name() {
    let sandbox = Sandbox::new();
    let repo = make_repo(&sandbox, "clean");

    assert_eq!(
        git_segment(&render_in(&sandbox, &repo)),
        format!(" {ICON_BRANCH} main ")
    );
}

#[test]
fn working_tree_changes_are_counted_by_kind() {
    let sandbox = Sandbox::new();
    let repo = make_repo(&sandbox, "changes");
    git(&sandbox, &repo, &["switch", "-qc", "feature"]);
    std::fs::write(repo.join("tracked"), "b\n").unwrap();
    std::fs::write(repo.join("staged"), "x\n").unwrap();
    git(&sandbox, &repo, &["add", "staged"]);
    std::fs::write(repo.join("untracked1"), "y\n").unwrap();
    std::fs::write(repo.join("untracked2"), "z\n").unwrap();

    assert_eq!(
        git_segment(&render_in(&sandbox, &repo)),
        format!(" {ICON_BRANCH} feature {ICON_MODIFIED} ?2 ~1 {ICON_STAGED} 1 "),
    );
}

#[test]
fn stashes_are_counted_ahead_of_everything_else() {
    let sandbox = Sandbox::new();
    let repo = make_repo(&sandbox, "stash");
    std::fs::write(repo.join("tracked"), "b\n").unwrap();
    git(&sandbox, &repo, &["stash", "-q"]);
    std::fs::write(repo.join("tracked"), "c\n").unwrap();
    git(&sandbox, &repo, &["stash", "-q"]);
    std::fs::write(repo.join("tracked"), "d\n").unwrap();

    assert_eq!(
        git_segment(&render_in(&sandbox, &repo)),
        format!(" {ICON_BRANCH} main {ICON_STASH} 2 {ICON_MODIFIED} ~1 "),
    );
}

/// A repository on branch feature tracking local branch base, with `ahead`
/// commits only feature has and `behind` only base has.
fn make_tracking_repo(
    sandbox: &Sandbox,
    name: &str,
    ahead: u32,
    behind: u32,
) -> std::path::PathBuf {
    let repo = make_repo(sandbox, name);
    git(sandbox, &repo, &["branch", "-q", "base"]);
    git(sandbox, &repo, &["switch", "-qc", "feature"]);
    git(sandbox, &repo, &["branch", "-q", "--set-upstream-to=base"]);
    for _ in 0..ahead {
        git(
            sandbox,
            &repo,
            &["commit", "-q", "--allow-empty", "-m", "ahead"],
        );
    }
    git(sandbox, &repo, &["switch", "-q", "base"]);
    for _ in 0..behind {
        git(
            sandbox,
            &repo,
            &["commit", "-q", "--allow-empty", "-m", "behind"],
        );
    }
    git(sandbox, &repo, &["switch", "-q", "feature"]);
    repo
}

#[test]
fn commits_ahead_of_the_upstream_are_counted() {
    let sandbox = Sandbox::new();
    let repo = make_tracking_repo(&sandbox, "ahead", 2, 0);

    assert_eq!(
        git_segment(&render_in(&sandbox, &repo)),
        format!(" {ICON_BRANCH} feature ⇡2 ")
    );
}

#[test]
fn commits_behind_the_upstream_are_counted() {
    let sandbox = Sandbox::new();
    let repo = make_tracking_repo(&sandbox, "behind", 0, 3);

    assert_eq!(
        git_segment(&render_in(&sandbox, &repo)),
        format!(" {ICON_BRANCH} feature ⇣3 ")
    );
}

#[test]
fn a_diverged_branch_shows_both_ways() {
    let sandbox = Sandbox::new();
    let repo = make_tracking_repo(&sandbox, "diverged", 1, 1);

    assert_eq!(
        git_segment(&render_in(&sandbox, &repo)),
        format!(" {ICON_BRANCH} feature ⇕ ")
    );
}

#[test]
fn a_detached_head_reads_as_head() {
    let sandbox = Sandbox::new();
    let repo = make_repo(&sandbox, "detached");
    git(&sandbox, &repo, &["switch", "-q", "--detach"]);

    assert_eq!(
        git_segment(&render_in(&sandbox, &repo)),
        format!(" {ICON_BRANCH} HEAD ")
    );
}

/* Planted rather than staged with a real conflicting rebase: the files are
 * all the statusline reads, and these are the ones git writes. */
#[test]
fn a_rebase_in_progress_shows_its_step() {
    let sandbox = Sandbox::new();
    let repo = make_repo(&sandbox, "rebase");
    std::fs::create_dir(repo.join(".git/rebase-merge")).unwrap();
    std::fs::write(repo.join(".git/rebase-merge/msgnum"), "2\n").unwrap();
    std::fs::write(repo.join(".git/rebase-merge/end"), "5\n").unwrap();

    assert_eq!(
        git_segment(&render_in(&sandbox, &repo)),
        format!(" {ICON_BRANCH} main {ICON_REBASE} 2/5 "),
    );
}

#[test]
fn a_merge_in_progress_is_flagged() {
    let sandbox = Sandbox::new();
    let repo = make_repo(&sandbox, "merge");
    std::fs::copy(repo.join(".git/HEAD"), repo.join(".git/MERGE_HEAD")).unwrap();

    assert_eq!(
        git_segment(&render_in(&sandbox, &repo)),
        format!(" {ICON_BRANCH} main {ICON_MERGE} "),
    );
}

/* Worktrunk's layout, <repo>.<sanitized branch>, so the worktree name says
 * nothing the branch does not and the branch icon becomes the tree instead. */
#[test]
fn a_linked_worktree_named_for_its_branch_shows_the_tree() {
    let sandbox = Sandbox::new();
    let repo = make_repo(&sandbox, "wtrepo");
    let worktree = sandbox.root().join("wtrepo.feature-x");
    git(
        &sandbox,
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "feature/x",
            &worktree.display().to_string(),
        ],
    );

    assert_eq!(
        git_segment(&render_in(&sandbox, &worktree)),
        " 🌳feature/x "
    );
}

/* git names the git directory absolutely and the common directory relative
 * to a subdirectory, so the two only compare equal once both are absolute.
 */
#[test]
fn a_subdirectory_of_an_ordinary_clone_is_not_a_linked_worktree() {
    let sandbox = Sandbox::new();
    let repo = make_repo(&sandbox, "subdir");
    let sub = repo.join("sub");
    std::fs::create_dir(&sub).unwrap();

    assert_eq!(
        git_segment(&render_in(&sandbox, &sub)),
        format!(" {ICON_BRANCH} main "),
    );
}

#[test]
fn shows_the_repository_the_payload_names_rather_than_the_process_cwd() {
    let sandbox = Sandbox::new();
    let repo = make_repo(&sandbox, "named");
    let elsewhere = sandbox.root().join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();

    let line = visible(
        &run(
            &sandbox,
            &elsewhere,
            &payload(Some(0.0), &repo.display().to_string()),
            &[],
        )
        .0,
    );

    assert_eq!(git_segment(&line), format!(" {ICON_BRANCH} main "));
}

#[test]
fn a_directory_outside_git_has_no_git_segment() {
    let sandbox = Sandbox::new();
    let dir = sandbox.root().join("plain");
    std::fs::create_dir_all(&dir).unwrap();

    let line = render_in(&sandbox, &dir);

    assert!(!line.contains(ICON_BRANCH), "{line}");
    assert!(!line.contains("HEAD"), "{line}");
}
