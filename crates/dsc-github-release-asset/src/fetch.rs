//! The releases API, the one side effect this resource adds to
//! `dotfiles-dsc-install`'s.

use dotfiles_dsc_github_release_asset::error::Error;
use dotfiles_dsc_install::fetch;

/// The releases API's JSON for `repo`'s release at `tag`, asked with
/// `token` when given.
///
/// # Errors
///
/// When curl can't fetch it.
pub fn release(repo: &str, tag: &str, token: Option<&str>) -> Result<String, Error> {
    let authorization = token.map(|token| format!("Authorization: Bearer {token}"));
    fetch::text_with_secret(
        &format!("https://api.github.com/repos/{repo}/releases/tags/{tag}"),
        &["Accept: application/vnd.github+json"],
        authorization.as_deref(),
    )
    .map_err(|source| Error::ReleaseUnfetchable {
        repo: repo.to_owned(),
        tag: tag.to_owned(),
        source,
    })
}
