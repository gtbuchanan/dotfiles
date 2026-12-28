//! A `NuGet` v2 feed's side: where a package and its metadata live, and what
//! the metadata says about the package.

use crate::error::Error;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use dotfiles_dsc_install::digest::Digest;

/// The URL of the metadata `feed` publishes for `name` at `version`.
#[must_use]
pub fn metadata_url(feed: &str, name: &str, version: &str) -> String {
    format!(
        "{}/Packages(Id='{name}',Version='{version}')",
        feed.trim_end_matches('/')
    )
}

/// The URL `feed` serves the `.nupkg` of `name` at `version` from.
#[must_use]
pub fn package_url(feed: &str, name: &str, version: &str) -> String {
    format!("{}/package/{name}/{version}", feed.trim_end_matches('/'))
}

/// What a feed publishes about one package version.
#[derive(Debug, PartialEq, Eq)]
pub struct Package {
    /// The `.nupkg`'s digest.
    pub digest: Digest,
    /// The names of the packages it depends on.
    pub dependencies: Vec<String>,
}

/// The package a feed's metadata entry describes.
///
/// # Errors
///
/// When the entry isn't XML, lacks a hash, or hashes with anything but
/// SHA-512.
pub fn package(entry: &str) -> Result<Package, Error> {
    let document = roxmltree::Document::parse(entry)
        .map_err(|source| Error::FeedEntryUnparsable { source })?;
    let property = |name: &str| {
        document
            .descendants()
            .find(|node| node.tag_name().name() == name)
            .and_then(|node| node.text())
            .unwrap_or_default()
    };
    let algorithm = property("PackageHashAlgorithm");
    if algorithm != "SHA512" {
        return Err(Error::HashAlgorithmUnsupported {
            algorithm: algorithm.to_owned(),
        });
    }
    let hash = STANDARD
        .decode(property("PackageHash"))
        .map_err(|source| Error::HashUndecodable { source })?;
    if hash.is_empty() {
        return Err(Error::NoHash);
    }
    /* NuGet v2 joins dependencies with `|`, each `name:range:framework`. */
    let dependencies = property("Dependencies")
        .split('|')
        .filter_map(|dependency| dependency.split(':').next())
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect();
    Ok(Package {
        digest: Digest::Sha512(hex::encode(hash)),
        dependencies,
    })
}

#[cfg(test)]
mod tests {
    use super::{Package, metadata_url, package, package_url};
    use crate::error::Error;
    use dotfiles_dsc_install::digest::Digest;

    const FEED: &str = "https://www.powershellgallery.com/api/v2";

    /* An entry trimmed from the Gallery's answer for posh-git 1.1.0. */
    fn entry(dependencies: &str, algorithm: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="utf-8"?><entry xml:base="{FEED}" xmlns="http://www.w3.org/2005/Atom" xmlns:d="http://schemas.microsoft.com/ado/2007/08/dataservices" xmlns:m="http://schemas.microsoft.com/ado/2007/08/dataservices/metadata"><m:properties><d:Id>posh-git</d:Id><d:Version>1.1.0</d:Version>{dependencies}<d:PackageHash>uX4VO/RqrlJJVygM1p9YIblDYG1DoNfuOUrsKk7yMz3gdKg4TnplU/zSfdEj10fywTeTMYjq+2y1ZrDbEhN3UQ==</d:PackageHash><d:PackageHashAlgorithm>{algorithm}</d:PackageHashAlgorithm></m:properties></entry>"#
        )
    }

    /* The same hash as hex, converted independently with .NET. */
    const POSH_GIT_SHA512: &str = "b97e153bf46aae524957280cd69f5821b943606d43a0d7ee394aec2a4ef2333de074a8384e7a6553fcd27dd123d747f2c137933188eafb6cb566b0db12137751";

    #[test]
    fn names_the_metadata_of_a_version() {
        assert_eq!(
            metadata_url(FEED, "posh-git", "1.1.0"),
            "https://www.powershellgallery.com/api/v2/Packages(Id='posh-git',Version='1.1.0')"
        );
    }

    #[test]
    fn names_the_package_of_a_version() {
        assert_eq!(
            package_url(FEED, "posh-git", "1.1.0"),
            "https://www.powershellgallery.com/api/v2/package/posh-git/1.1.0"
        );
    }

    #[test]
    fn joins_a_feed_given_with_a_trailing_slash() {
        assert_eq!(
            package_url(&format!("{FEED}/"), "posh-git", "1.1.0"),
            "https://www.powershellgallery.com/api/v2/package/posh-git/1.1.0"
        );
    }

    #[test]
    fn reads_the_digest_as_hex() {
        assert_eq!(
            package(&entry("<d:Dependencies></d:Dependencies>", "SHA512")).ok(),
            Some(Package {
                digest: Digest::Sha512(POSH_GIT_SHA512.to_owned()),
                dependencies: Vec::new(),
            })
        );
    }

    #[test]
    fn reads_each_dependency_by_name() {
        let dependencies =
            "<d:Dependencies>Az.Accounts:[3.0.0, ):|Az.Advisor:[2.0.1, 2.0.1]:</d:Dependencies>";
        assert_eq!(
            package(&entry(dependencies, "SHA512"))
                .map(|package| package.dependencies)
                .ok(),
            Some(vec!["Az.Accounts".to_owned(), "Az.Advisor".to_owned()])
        );
    }

    #[test]
    fn reads_no_dependencies_where_the_element_is_absent() {
        assert_eq!(
            package(&entry("", "SHA512"))
                .map(|package| package.dependencies)
                .ok(),
            Some(Vec::new())
        );
    }

    #[test]
    fn refuses_a_hash_by_another_algorithm() {
        assert!(matches!(
            package(&entry("", "SHA256")),
            Err(Error::HashAlgorithmUnsupported { algorithm }) if algorithm == "SHA256"
        ));
    }

    #[test]
    fn refuses_an_entry_without_a_hash() {
        assert!(matches!(
            package(
                r#"<entry xmlns:d="d"><d:Id>posh-git</d:Id><d:PackageHashAlgorithm>SHA512</d:PackageHashAlgorithm></entry>"#
            ),
            Err(Error::NoHash)
        ));
    }

    #[test]
    fn refuses_an_entry_that_is_not_xml() {
        assert!(matches!(
            package("Not Found"),
            Err(Error::FeedEntryUnparsable { .. })
        ));
    }
}
