//! `dsc-download`: the `Dotfiles/Download` DSC resource, which keeps one
//! download, from any URL, installed into a directory: extracted when it is an
//! archive, or as an executable. dsc runs it per instance as `get`, `test` or
//! `set`, passing the instance as JSON. `dsc-download manifest` prints the
//! resource manifest dsc discovers it by.

use dotfiles_dsc_download::effects::Effects;
use dotfiles_dsc_download::error::Error;
use dotfiles_dsc_download::event::Event;
use dotfiles_dsc_download::record::STAMP;
use dotfiles_dsc_download::resource::Download;
use dotfiles_dsc_install::digest::Digest;
use dotfiles_dsc_install::fetch;
use dotfiles_dsc_install::unpack::Unpack;
use dotfiles_dsc_resource::Log;
use std::path::Path;
use std::process::ExitCode;

/// The name dsc knows the resource by, which its messages carry.
const NAME: &str = "dsc-download";

const LOG: Log = Log::new(NAME);

/// `event` as the line dsc shows.
fn render(event: &Event) -> String {
    match event {
        Event::Downloading { url } => format!("downloading {url}"),
    }
}

/// The resource's effects as the binary has them: fetches through curl, the
/// install through `dotfiles-dsc-install`, and progress on stderr where dsc
/// reads it.
struct Live;

impl Effects for Live {
    fn sums(&self, url: &str) -> Result<String, Error> {
        fetch::text(url, &[]).map_err(Error::InstallStep)
    }

    fn install(
        &self,
        path: &Path,
        url: &str,
        digest: &str,
        unpack: &Unpack,
        record: &str,
    ) -> Result<(), Error> {
        dotfiles_dsc_install::update(
            path,
            STAMP,
            url,
            &Digest::Sha256(digest.to_owned()),
            unpack,
            record,
        )
        .map_err(Error::InstallStep)
    }

    fn report(&self, event: Event) {
        LOG.info(&render(&event));
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run_with_manifest(
        NAME,
        env!("CARGO_PKG_VERSION"),
        &Download::new(Live),
        dotfiles_dsc_resource::render_chain,
    )
}
