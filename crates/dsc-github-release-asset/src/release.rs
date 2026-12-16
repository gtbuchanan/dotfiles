//! What GitHub's releases API reports about an asset, and whether an install
//! matches it.

use serde::Deserialize;

#[derive(Deserialize)]
struct Release {
    assets: Vec<ReleaseAsset>,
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
}

/// The asset named `name` in `release`, the releases API's JSON for one
/// release.
///
/// # Errors
///
/// When the JSON isn't a release, it has no asset by that name, or GitHub
/// reports no sha256 for it.
pub fn asset(release: &str, name: &str) -> Result<Asset, String> {
    let release: Release = serde_json::from_str(release)
        .map_err(|error| format!("couldn't read the release: {error}"))?;
    let found = release
        .assets
        .into_iter()
        .find(|asset| asset.name == name)
        .ok_or_else(|| format!("the release has no asset named {name}"))?;
    let digest = found
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .ok_or_else(|| format!("GitHub reports no sha256 for {name}"))?
        .to_ascii_lowercase();
    Ok(Asset {
        url: found.browser_download_url,
        digest,
    })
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
            asset(RELEASE, "WezTerm-windows-nightly.zip"),
            Ok(Asset {
                url: "https://example.test/WezTerm-windows-nightly.zip".to_owned(),
                digest: "1b8e69e4".to_owned(),
            })
        );
    }

    #[test]
    fn rejects_a_release_without_the_asset() {
        assert!(asset(RELEASE, "WezTerm-linux-nightly.zip").is_err());
    }

    #[test]
    fn rejects_an_asset_without_a_sha256() {
        assert!(asset(RELEASE, "WezTerm-macos-nightly.zip").is_err());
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
