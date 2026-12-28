//! `dsc-github-release-asset`: the `Dotfiles/GitHubReleaseAsset` DSC
//! resource, which keeps one release asset's archive extracted into a
//! directory, at the build GitHub currently serves under its tag. dsc runs it
//! per instance as `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-github-release-asset.dsc.resource.json beside this crate's manifest.

mod fetch;

use dotfiles_dsc_github_release_asset::auth;
use dotfiles_dsc_github_release_asset::effects::Effects;
use dotfiles_dsc_github_release_asset::error::Error;
use dotfiles_dsc_github_release_asset::event::Event;
use dotfiles_dsc_github_release_asset::record::STAMP;
use dotfiles_dsc_github_release_asset::release::Asset;
use dotfiles_dsc_github_release_asset::resource::GitHubReleaseAsset;
use dotfiles_dsc_install::digest::Digest;
use dotfiles_dsc_install::unpack::Unpack;
use dotfiles_dsc_resource::Log;
use std::path::Path;
use std::process::ExitCode;
use std::time::SystemTime;

/// The name dsc knows the resource by, which its messages carry.
const NAME: &str = "dsc-github-release-asset";

const LOG: Log = Log::new(NAME);

/// `event` as the line dsc shows.
fn render(event: &Event) -> String {
    match event {
        Event::Downloading { repo, tag, asset } => {
            format!("downloading {asset} from {repo} {tag}")
        }
        Event::Unreachable { error } => render_error(error),
    }
}

/// `error` worded for dsc, which quotes it to whoever ran the configuration.
fn render_error(error: &Error) -> String {
    match error {
        Error::CheckEveryNotDuration { every, source } => {
            format!("checkEvery {every:?} isn't a duration: {source}")
        }
        Error::GitHubUnreachableUninstalled => {
            "GitHub can't be reached, and the desired build isn't installed".to_owned()
        }
        Error::ReleaseUnreadable { source } => format!("couldn't read the release: {source}"),
        Error::ReleaseNotImmutable { name } => format!(
            "GitHub doesn't report the release as immutable, so its {name} could be replaced"
        ),
        Error::NoAsset { name } => format!("the release has no asset named {name}"),
        Error::NoSha256 { name } => format!("GitHub reports no sha256 for {name}"),
        Error::PinMismatch { served, pinned } => {
            format!("GitHub serves a build with sha256 {served}, not the pinned {pinned}")
        }
        Error::RecordUnserializable { source } => format!("couldn't record the install: {source}"),
        Error::RecordUnwritable { source } => format!("couldn't record the install: {source}"),
        Error::InstallUndeletable { source } => format!("couldn't remove the install: {source}"),
        Error::ReleaseUnfetchable { repo, tag, source } => format!(
            "couldn't fetch {repo}'s {tag} release: {}",
            dotfiles_dsc_install::render::render_error(source)
        ),
        Error::InstallStep(error) => dotfiles_dsc_install::render::render_error(error),
    }
}

/// The resource's effects as the binary has them: GitHub through curl, the
/// install through `dotfiles-dsc-install`, the system clock, and progress and
/// warnings on stderr where dsc reads them.
struct Live;

impl Effects for Live {
    fn release(&self, repo: &str, tag: &str) -> Result<String, Error> {
        let token = auth::token(|name| std::env::var(name).ok());
        fetch::release(repo, tag, token.as_deref())
    }

    fn install(
        &self,
        path: &Path,
        asset: &Asset,
        unpack: &Unpack,
        record: &str,
    ) -> Result<(), Error> {
        dotfiles_dsc_install::update(
            path,
            STAMP,
            &asset.url,
            &Digest::Sha256(asset.digest.clone()),
            unpack,
            record,
        )
        .map_err(Error::InstallStep)
    }

    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    fn report(&self, event: Event) {
        let line = render(&event);
        match event {
            Event::Downloading { .. } => LOG.info(&line),
            Event::Unreachable { .. } => LOG.warn(&line),
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run(NAME, &GitHubReleaseAsset::new(Live), render_error)
}

#[cfg(test)]
mod tests {
    use super::render_error;
    use dotfiles_dsc_github_release_asset::error::Error;
    use std::io;

    #[test]
    fn words_a_release_that_is_not_json() {
        let source = serde_json::from_str::<serde_json::Value>("{").expect_err("not JSON");
        let error = Error::ReleaseUnreadable { source };
        assert_eq!(
            render_error(&error),
            "couldn't read the release: EOF while parsing an object at line 1 column 1"
        );
    }

    #[test]
    fn words_a_release_github_does_not_report_immutable() {
        let error = Error::ReleaseNotImmutable {
            name: "tool.tar.gz".to_owned(),
        };
        assert_eq!(
            render_error(&error),
            "GitHub doesn't report the release as immutable, so its tool.tar.gz could be replaced"
        );
    }

    #[test]
    fn words_an_asset_without_a_sha256() {
        let error = Error::NoSha256 {
            name: "tool.tar.gz".to_owned(),
        };
        assert_eq!(
            render_error(&error),
            "GitHub reports no sha256 for tool.tar.gz"
        );
    }

    #[test]
    fn words_an_unwritable_record() {
        let error = Error::RecordUnwritable {
            source: io::Error::other("access denied"),
        };
        assert_eq!(
            render_error(&error),
            "couldn't record the install: access denied"
        );
    }

    #[test]
    fn words_an_undeletable_install() {
        let error = Error::InstallUndeletable {
            source: io::Error::other("access denied"),
        };
        assert_eq!(
            render_error(&error),
            "couldn't remove the install: access denied"
        );
    }
}
