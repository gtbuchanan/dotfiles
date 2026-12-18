//! `dsc-download`: the `Dotfiles/Download` DSC resource, which keeps one
//! download, from any URL, installed into a directory: extracted when it is an
//! archive, or as an executable. dsc runs it per instance as `get`, `test` or
//! `set`, passing the instance as JSON; see dsc-download.dsc.resource.json
//! beside this crate's manifest.

use dotfiles_dsc_download::record::{self, Record};
use dotfiles_dsc_download::source::{self, Source};
use dotfiles_dsc_download::sums;
use dotfiles_dsc_install::digest::Digest;
use dotfiles_dsc_install::unpack::{self, Unpack};
use dotfiles_dsc_install::{fetch, swap};
use dotfiles_dsc_resource::Resource;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

/// The file in the install directory that records the installed download.
const STAMP: &str = ".download";

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    url: String,
    path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    checksums: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    strip_components: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    executable: Option<String>,
    #[serde(rename = "_exist", default = "dotfiles_dsc_resource::default_true")]
    exist: bool,
    /// Reported, never asked for: the sha256 of the installed download, so a
    /// set that updates it shows as a change.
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
        let installed = self.installed();
        Instance {
            url: self.url.clone(),
            path: self.path.clone(),
            sha256: self.sha256.clone(),
            checksums: self.checksums.clone(),
            strip_components: self.strip_components,
            executable: self.executable.clone(),
            exist: installed.is_some(),
            digest: installed.map(|record| record.digest),
            in_desired_state: None,
        }
    }

    /// What the install directory records about the download in it.
    fn installed(&self) -> Option<Record> {
        swap::installed(&self.path, STAMP).and_then(|text| Record::parse(&text))
    }

    fn source(&self) -> Result<Source, String> {
        source::source(self.sha256.as_deref(), self.checksums.as_deref())
    }

    /// How the download becomes its files.
    fn unpack(&self) -> Result<Unpack, String> {
        unpack::unpack(self.strip_components, self.executable.as_deref())
    }

    /// Rejects an instance that can't be applied, before anything runs.
    fn validate(&self) -> Result<(), String> {
        self.source()?;
        self.unpack()?;
        Ok(())
    }

    fn in_desired_state(&self) -> bool {
        record::in_desired_state(
            self.exist,
            self.installed().as_ref(),
            &self.url,
            self.sha256.as_deref(),
        )
    }

    /// The sha256 the download must have.
    fn digest(&self) -> Result<String, String> {
        match self.source()? {
            Source::Digest(digest) => Ok(digest),
            Source::Sums(checksums) => {
                let name = source::file_name(&self.url)
                    .ok_or_else(|| format!("{} names no file to look up", self.url))?;
                let text = fetch::text(&checksums, &[])?;
                sums::lookup(&text, name)
                    .ok_or_else(|| format!("{checksums} publishes no sha256 for {name}"))
            }
        }
    }

    /// Downloads `url`, unpacks it, and swaps it into `path`.
    fn update(&self) -> Result<(), String> {
        let unpack = self.unpack()?;
        let digest = self.digest()?;
        let record = Record {
            url: self.url.clone(),
            digest: digest.clone(),
        }
        .render()?;
        dotfiles_dsc_install::update(
            &self.path,
            STAMP,
            &self.url,
            &Digest::Sha256(digest),
            &unpack,
            &record,
        )
    }
}

/// The resource: one download installed into a directory, as `Instance`
/// describes.
struct Download;

impl Resource for Download {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.actual())
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        instance.validate()?;
        let mut state = instance.actual();
        state.in_desired_state = Some(instance.in_desired_state());
        Ok(state)
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        instance.validate()?;
        if instance.in_desired_state() {
            return Ok(instance.actual());
        }
        if instance.exist {
            instance.update()?;
        } else {
            fs::remove_dir_all(&instance.path)
                .map_err(|error| format!("couldn't remove the install: {error}"))?;
        }
        Ok(instance.actual())
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-download", &Download)
}
