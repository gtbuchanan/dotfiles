//! The releases API, the one side effect this resource adds to
//! `dotfiles-dsc-install`'s.

use dotfiles_dsc_install::fetch;

/// The releases API's JSON for `repo`'s release at `tag`.
///
/// # Errors
///
/// When curl can't fetch it.
pub fn release(repo: &str, tag: &str) -> Result<String, String> {
    fetch::text(
        &format!("https://api.github.com/repos/{repo}/releases/tags/{tag}"),
        &["Accept: application/vnd.github+json"],
    )
    .map_err(|error| format!("couldn't fetch {repo}'s {tag} release: {error}"))
}
