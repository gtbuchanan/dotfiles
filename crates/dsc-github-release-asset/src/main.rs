//! `dsc-github-release-asset`: the `Dotfiles/GitHubReleaseAsset` DSC
//! resource, which keeps one release asset's archive extracted into a
//! directory, at the build GitHub currently serves under its tag. dsc runs it
//! per instance as `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-github-release-asset.dsc.resource.json beside this crate's manifest.

mod fetch;

use dotfiles_dsc_github_release_asset::record::{self, Installed};
use dotfiles_dsc_github_release_asset::release::{self, Latest, in_desired_state};
use dotfiles_dsc_github_release_asset::swap;
use dotfiles_dsc_github_release_asset::unpack::{self, Unpack};
use dotfiles_dsc_resource::Resource;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

fn yes() -> bool {
    true
}

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    repo: String,
    tag: String,
    asset: String,
    path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    strip_components: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    executable: Option<String>,
    #[serde(default = "yes")]
    require_immutable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    check_every: Option<String>,
    #[serde(rename = "_exist", default = "yes")]
    exist: bool,
    /// Reported, never asked for: the sha256 of the installed build, so a set
    /// that updates it shows as a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    digest: Option<String>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    in_desired_state: Option<bool>,
}

impl Instance {
    /// This instance as installed now.
    fn actual(&self) -> Instance {
        let digest = self
            .installed()
            .map(|installed| installed.digest().to_owned());
        Instance {
            repo: self.repo.clone(),
            tag: self.tag.clone(),
            asset: self.asset.clone(),
            path: self.path.clone(),
            strip_components: self.strip_components,
            executable: self.executable.clone(),
            require_immutable: self.require_immutable,
            check_every: self.check_every.clone(),
            exist: digest.is_some(),
            digest,
            in_desired_state: None,
        }
    }

    fn immutability(&self) -> release::Immutability {
        if self.require_immutable {
            release::Immutability::Required
        } else {
            release::Immutability::Optional
        }
    }

    /// The asset GitHub serves now, or none when it can't be reached.
    fn latest(&self) -> Result<Option<release::Asset>, String> {
        match fetch::release(&self.repo, &self.tag) {
            Ok(json) => release::asset(&json, &self.asset, self.immutability()).map(Some),
            Err(error) => {
                eprintln!("dsc-github-release-asset: {error}");
                Ok(None)
            }
        }
    }

    /// How long GitHub's confirmation of a mutable release stands.
    fn check_every(&self) -> Result<Option<Duration>, String> {
        self.check_every
            .as_deref()
            .map(|every| {
                humantime::parse_duration(every)
                    .map_err(|error| format!("checkEvery {every:?} isn't a duration: {error}"))
            })
            .transpose()
    }

    /// How this instance's asset becomes its files.
    fn unpack(&self) -> Result<Unpack, String> {
        unpack::unpack(self.strip_components, self.executable.as_deref())
    }

    /// What the install directory records about the build in it.
    fn installed(&self) -> Option<Installed> {
        swap::installed(&self.path).and_then(|text| Installed::parse(&text))
    }

    /// Whether GitHub needn't be asked about the install: it's from an
    /// immutable release of this tag, or GitHub confirmed it within
    /// `checkEvery`.
    fn settled(&self, check_every: Option<Duration>) -> bool {
        self.exist
            && record::settled(
                self.installed().as_ref(),
                &self.tag,
                SystemTime::now(),
                check_every,
            )
    }

    /// Records that GitHub confirmed the install just now, so the next
    /// `checkEvery` of applies needn't ask it again.
    fn confirm(&self) -> Result<(), String> {
        let Some(Installed::Recorded(record)) = self.installed() else {
            return Ok(());
        };
        record
            .checked_at(SystemTime::now())
            .render()
            .and_then(|record| {
                fs::write(self.path.join(swap::STAMP), record)
                    .map_err(|error| format!("couldn't record the check: {error}"))
            })
    }

    /// Whether the install matches `latest`.
    fn in_desired_state(&self, latest: Option<&release::Asset>) -> bool {
        let latest = latest.map_or(Latest::Unreachable, |asset| Latest::Known(&asset.digest));
        let installed = self.installed();
        let digest = installed.as_ref().map(Installed::digest);
        in_desired_state(self.exist, digest, latest)
    }
}

/// Where a set stages its work: beside the install directory, so that moving
/// files into it is a rename on the same volume.
fn scratch(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Downloads `asset`, extracts it, and swaps it into `instance.path`.
fn update(instance: &Instance, asset: &release::Asset) -> Result<(), String> {
    let unpack = instance.unpack()?;
    let archive = scratch(&instance.path, ".download");
    let staging = scratch(&instance.path, ".staging");
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|error| format!("couldn't stage the build: {error}"))?;
    let installed = fetch::download(&asset.url, &archive, &asset.digest)
        .and_then(|()| match &unpack {
            Unpack::Archive { strip } => fetch::extract(&archive, &staging, *strip),
            Unpack::Executable { name } => unpack::place(&archive, &staging, name)
                .map_err(|error| format!("couldn't place {name}: {error}")),
        })
        .and_then(|()| {
            let record = record::Record {
                digest: asset.digest.clone(),
                tag: instance.tag.clone(),
                immutable: asset.immutable,
                checked: None,
            }
            .checked_at(SystemTime::now());
            record.render().and_then(|record| {
                swap::install(&staging, &instance.path, &record)
                    .map_err(|error| format!("couldn't install the build: {error}"))
            })
        });
    let _ = fs::remove_file(&archive);
    let _ = fs::remove_dir_all(&staging);
    installed
}

/// The resource: one release asset extracted into a directory, as `Instance`
/// describes.
struct GitHubReleaseAsset;

impl Resource for GitHubReleaseAsset {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.actual())
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        instance.unpack()?;
        if instance.settled(instance.check_every()?) {
            let mut state = instance.actual();
            state.in_desired_state = Some(true);
            return Ok(state);
        }
        let latest = if instance.exist {
            instance.latest()?
        } else {
            None
        };
        let mut state = instance.actual();
        state.in_desired_state = Some(instance.in_desired_state(latest.as_ref()));
        Ok(state)
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        instance.unpack()?;
        let check_every = instance.check_every()?;
        if !instance.exist {
            if instance.path.exists() {
                fs::remove_dir_all(&instance.path)
                    .map_err(|error| format!("couldn't remove the install: {error}"))?;
            }
            return Ok(instance.actual());
        }
        if instance.settled(check_every) {
            return Ok(instance.actual());
        }
        let latest = instance.latest()?;
        if !instance.in_desired_state(latest.as_ref()) {
            let asset = latest.ok_or("GitHub can't be reached, and nothing is installed")?;
            update(instance, &asset)?;
        } else if latest.is_some() && check_every.is_some() {
            instance.confirm()?;
        }
        Ok(instance.actual())
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-github-release-asset", &GitHubReleaseAsset)
}
