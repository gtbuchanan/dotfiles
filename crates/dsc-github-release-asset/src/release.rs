//! What GitHub's releases API reports about an asset, and whether an install
//! matches it.

use crate::error::Error;
use serde::Deserialize;

#[derive(Deserialize)]
struct Release {
    assets: Vec<ReleaseAsset>,
    #[serde(default)]
    immutable: bool,
}

#[derive(Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

/// A release asset: where to download it, and the sha256 GitHub computed for
/// it, as lowercase hex.
#[derive(Debug, PartialEq, Eq)]
pub struct Asset {
    pub url: String,
    pub digest: String,
    pub immutable: bool,
}

/// Whether an instance accepts a release GitHub doesn't report as immutable.
#[derive(Clone, Copy)]
pub enum Immutability {
    /// Only an immutable release, whose tag can't move and whose assets
    /// can't be replaced, so pinning its tag pins the bytes.
    Required,
    /// Any release, such as one under a rolling tag like `nightly`.
    Optional,
}

/// The asset named `name` in `release`, the releases API's JSON for one
/// release.
///
/// # Errors
///
/// When the JSON isn't a release, it has no asset by that name, GitHub
/// reports no sha256 for it, or `immutability` requires an immutable release
/// and this one isn't.
pub fn asset(release: &str, name: &str, immutability: Immutability) -> Result<Asset, Error> {
    let release: Release =
        serde_json::from_str(release).map_err(|source| Error::ReleaseUnreadable { source })?;
    if matches!(immutability, Immutability::Required) && !release.immutable {
        return Err(Error::ReleaseNotImmutable {
            name: name.to_owned(),
        });
    }
    let found = release
        .assets
        .into_iter()
        .find(|asset| asset.name == name)
        .ok_or_else(|| Error::NoAsset {
            name: name.to_owned(),
        })?;
    let digest = found
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .ok_or_else(|| Error::NoSha256 {
            name: name.to_owned(),
        })?
        .to_ascii_lowercase();
    Ok(Asset {
        url: found.browser_download_url,
        digest,
        immutable: release.immutable,
    })
}

/// `asset`, when its sha256 is `pinned` or nothing is pinned.
///
/// # Errors
///
/// When GitHub serves a build other than the one pinned.
pub fn verified(asset: Asset, pinned: Option<&str>) -> Result<Asset, Error> {
    match pinned {
        Some(pinned) if !asset.digest.eq_ignore_ascii_case(pinned) => Err(Error::PinMismatch {
            served: asset.digest,
            pinned: pinned.to_owned(),
        }),
        _ => Ok(asset),
    }
}

/// What the latest asset is, as far as the resource could find out.
#[derive(Clone, Copy)]
pub enum Latest<'a> {
    /// GitHub reported the asset with this digest.
    Known(&'a str),
    /// The releases API couldn't be reached.
    Unreachable,
}

/// Whether an install with digest `installed`, or none, is the desired state:
/// present at the latest digest when `exist`, absent when not. An install
/// counts as current when GitHub can't be reached, so an offline apply keeps
/// what it has rather than failing.
#[must_use]
pub fn in_desired_state(exist: bool, installed: Option<&str>, latest: Latest<'_>) -> bool {
    match (exist, installed, latest) {
        (false, installed, _) => installed.is_none(),
        (true, None, _) => false,
        (true, Some(_), Latest::Unreachable) => true,
        (true, Some(installed), Latest::Known(latest)) => installed == latest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Error;

    const IMMUTABLE: &str = r#"{
        "tag_name": "0.33.1",
        "immutable": true,
        "assets": [
            {
                "name": "pkl-linux-aarch64",
                "browser_download_url": "https://example.test/pkl-linux-aarch64",
                "digest": "sha256:aa"
            }
        ]
    }"#;

    const RELEASE: &str = r#"{
        "tag_name": "nightly",
        "assets": [
            {
                "name": "WezTerm-windows-nightly.zip",
                "browser_download_url": "https://example.test/WezTerm-windows-nightly.zip",
                "digest": "sha256:1b8e69e4"
            },
            {
                "name": "WezTerm-macos-nightly.zip",
                "browser_download_url": "https://example.test/WezTerm-macos-nightly.zip",
                "digest": null
            }
        ]
    }"#;

    #[test]
    fn finds_the_named_asset() {
        assert_eq!(
            asset(
                RELEASE,
                "WezTerm-windows-nightly.zip",
                Immutability::Optional
            )
            .ok(),
            Some(Asset {
                url: "https://example.test/WezTerm-windows-nightly.zip".to_owned(),
                digest: "1b8e69e4".to_owned(),
                immutable: false,
            })
        );
    }

    #[test]
    fn rejects_a_release_without_the_asset() {
        assert!(matches!(
            asset(RELEASE, "WezTerm-linux-nightly.zip", Immutability::Optional),
            Err(Error::NoAsset { .. })
        ));
    }

    #[test]
    fn rejects_an_asset_without_a_sha256() {
        assert!(matches!(
            asset(RELEASE, "WezTerm-macos-nightly.zip", Immutability::Optional),
            Err(Error::NoSha256 { name }) if name == "WezTerm-macos-nightly.zip"
        ));
    }

    #[test]
    fn refuses_a_release_without_immutability_when_required() {
        assert!(matches!(
            asset(
                RELEASE,
                "WezTerm-windows-nightly.zip",
                Immutability::Required
            ),
            Err(Error::ReleaseNotImmutable { .. })
        ));
    }

    #[test]
    fn refuses_a_release_marked_mutable_when_immutability_is_required() {
        let mutable = IMMUTABLE.replace(r#""immutable": true"#, r#""immutable": false"#);
        assert!(matches!(
            asset(&mutable, "pkl-linux-aarch64", Immutability::Required),
            Err(Error::ReleaseNotImmutable { name }) if name == "pkl-linux-aarch64"
        ));
    }

    #[test]
    fn serves_an_immutable_release_when_immutability_is_required() {
        assert_eq!(
            asset(IMMUTABLE, "pkl-linux-aarch64", Immutability::Required).ok(),
            Some(Asset {
                url: "https://example.test/pkl-linux-aarch64".to_owned(),
                digest: "aa".to_owned(),
                immutable: true,
            })
        );
    }

    fn served(digest: &str) -> Asset {
        Asset {
            url: "https://example.test/bw.zip".to_owned(),
            digest: digest.to_owned(),
            immutable: false,
        }
    }

    #[test]
    fn accepts_the_build_pinned() {
        assert_eq!(verified(served("aa"), Some("aa")).ok(), Some(served("aa")));
    }

    #[test]
    fn accepts_a_pin_in_upper_case() {
        // GitHub's digests come back lowercased; a pin may not be written so.
        assert_eq!(verified(served("aa"), Some("AA")).ok(), Some(served("aa")));
    }

    #[test]
    fn refuses_a_build_other_than_the_one_pinned() {
        assert!(matches!(
            verified(served("aa"), Some("bb")),
            Err(Error::PinMismatch { served, pinned }) if served == "aa" && pinned == "bb"
        ));
    }

    #[test]
    fn accepts_any_build_with_nothing_pinned() {
        assert_eq!(verified(served("aa"), None).ok(), Some(served("aa")));
    }

    #[test]
    fn is_in_state_at_the_latest_digest() {
        assert!(in_desired_state(true, Some("aa"), Latest::Known("aa")));
    }

    #[test]
    fn is_out_of_state_behind_the_latest_digest() {
        assert!(!in_desired_state(true, Some("aa"), Latest::Known("bb")));
    }

    #[test]
    fn is_out_of_state_with_nothing_installed() {
        assert!(!in_desired_state(true, None, Latest::Known("aa")));
    }

    #[test]
    fn keeps_an_install_when_github_is_unreachable() {
        assert!(in_desired_state(true, Some("aa"), Latest::Unreachable));
    }

    #[test]
    fn is_in_state_absent_with_nothing_installed() {
        assert!(in_desired_state(false, None, Latest::Unreachable));
    }

    #[test]
    fn is_out_of_state_absent_with_an_install() {
        assert!(!in_desired_state(false, Some("aa"), Latest::Known("aa")));
    }
}
