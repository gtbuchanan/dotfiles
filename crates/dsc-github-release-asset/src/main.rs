//! `dsc-github-release-asset`: the `Dotfiles/GitHubReleaseAsset` DSC resource,
//! which keeps one release asset's archive extracted into a directory, at the
//! build GitHub currently serves under its tag. dsc runs it per instance as
//! `get`, `test` or `set`, passing the instance as JSON.
//! `dsc-github-release-asset manifest` prints the resource manifest dsc
//! discovers it by.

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
        Event::Unreachable { error } => dotfiles_dsc_resource::render_chain(error),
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
    dotfiles_dsc_resource::run_with_manifest(
        NAME,
        env!("CARGO_PKG_VERSION"),
        &GitHubReleaseAsset::new(Live),
        dotfiles_dsc_resource::render_chain,
    )
}
