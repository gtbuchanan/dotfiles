//! `dsc-download`: the `Dotfiles/Download` DSC resource, which keeps one
//! download, from any URL, installed into a directory: extracted when it is an
//! archive, or as an executable. dsc runs it per instance as `get`, `test` or
//! `set`, passing the instance as JSON; see dsc-download.dsc.resource.json
//! beside this crate's manifest.

use dotfiles_dsc_download::effects::Effects;
use dotfiles_dsc_download::record::STAMP;
use dotfiles_dsc_download::resource::Download;
use dotfiles_dsc_install::digest::Digest;
use dotfiles_dsc_install::fetch;
use dotfiles_dsc_install::unpack::Unpack;
use std::path::Path;
use std::process::ExitCode;

/// The resource's effects as the binary has them: fetches through curl and
/// the install through `dotfiles-dsc-install`.
struct Live;

impl Effects for Live {
    fn sums(&self, url: &str) -> Result<String, String> {
        fetch::text(url, &[])
    }

    fn install(
        &self,
        path: &Path,
        url: &str,
        digest: &str,
        unpack: &Unpack,
        record: &str,
    ) -> Result<(), String> {
        dotfiles_dsc_install::update(
            path,
            STAMP,
            url,
            &Digest::Sha256(digest.to_owned()),
            unpack,
            record,
        )
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-download", &Download::new(Live))
}
