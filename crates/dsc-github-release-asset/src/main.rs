//! `dsc-github-release-asset`: the `Dotfiles/GitHubReleaseAsset` DSC
//! resource, which keeps one release asset's archive extracted into a
//! directory, at the build GitHub currently serves under its tag. dsc runs it
//! per instance as `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-github-release-asset.dsc.resource.json beside this crate's manifest.

mod fetch;

use dotfiles_dsc_github_release_asset::effects::Effects;
use dotfiles_dsc_github_release_asset::record::STAMP;
use dotfiles_dsc_github_release_asset::release::Asset;
use dotfiles_dsc_github_release_asset::resource::GitHubReleaseAsset;
use dotfiles_dsc_install::digest::Digest;
use dotfiles_dsc_install::unpack::Unpack;
use std::path::Path;
use std::process::ExitCode;
use std::time::SystemTime;

/// The resource's effects as the binary has them: GitHub through curl, the
/// install through `dotfiles-dsc-install`, and the system clock.
struct Live;

impl Effects for Live {
    fn release(&self, repo: &str, tag: &str) -> Result<String, String> {
        fetch::release(repo, tag)
    }

    fn install(
        &self,
        path: &Path,
        asset: &Asset,
        unpack: &Unpack,
        record: &str,
    ) -> Result<(), String> {
        dotfiles_dsc_install::update(
            path,
            STAMP,
            &asset.url,
            &Digest::Sha256(asset.digest.clone()),
            unpack,
            record,
        )
    }

    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-github-release-asset", &GitHubReleaseAsset::new(Live))
}
