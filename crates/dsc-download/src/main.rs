//! `dsc-download`: the `Dotfiles/Download` DSC resource, which keeps one
//! download, from any URL, installed into a directory: extracted when it is an
//! archive, or as an executable. dsc runs it per instance as `get`, `test` or
//! `set`, passing the instance as JSON; see dsc-download.dsc.resource.json
//! beside this crate's manifest.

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

/// `error` worded for dsc, which quotes it to whoever ran the configuration.
fn render_error(error: &Error) -> String {
    match error {
        Error::NotExactlyOneSource => "give either sha256 or checksums, not both".to_owned(),
        Error::NoFileName { url } => format!("{url} names no file to look up"),
        Error::SumsUnfetched { checksums } => format!("{checksums} wasn't fetched"),
        Error::NoSha256 { checksums, name } => {
            format!("{checksums} publishes no sha256 for {name}")
        }
        Error::RecordUnserializable { source } => format!("couldn't record the install: {source}"),
        Error::InstallUndeletable { source } => format!("couldn't remove the install: {source}"),
        Error::InstallStep(error) => dotfiles_dsc_install::render::render_error(error),
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run(NAME, &Download::new(Live), render_error)
}

#[cfg(test)]
mod tests {
    use super::render_error;
    use dotfiles_dsc_download::error::Error;
    use std::io;

    #[test]
    fn words_sums_that_were_not_fetched() {
        let error = Error::SumsUnfetched {
            checksums: "https://example.test/sums".to_owned(),
        };
        assert_eq!(
            render_error(&error),
            "https://example.test/sums wasn't fetched"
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
