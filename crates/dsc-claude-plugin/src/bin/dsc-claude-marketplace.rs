//! `dsc-claude-marketplace`: the `Dotfiles/ClaudeMarketplace` DSC resource,
//! which keeps one of Claude Code's plugin marketplaces added from a GitHub
//! repository, or removed. dsc runs it per instance as `get`, `test` or
//! `set`, passing the instance as JSON; see
//! dsc-claude-marketplace.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_claude_plugin::claude;
use dotfiles_dsc_claude_plugin::marketplace::{Desired, Held, commands, held, recorded, settled};
use dotfiles_dsc_claude_plugin::store::{self, Recorded};
use dotfiles_dsc_resource::Resource;
use serde::{Deserialize, Serialize};
use std::process::ExitCode;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    /// The name the marketplace's own manifest gives it.
    name: String,
    /// The GitHub repository it's added from, as `owner/repo`. Reported as
    /// Claude holds it now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    repo: Option<String>,
    /// Whether the marketplace is kept added. Reported false while it isn't.
    #[serde(
        rename = "_exist",
        default = "dotfiles_dsc_resource::default_true",
        skip_serializing_if = "dotfiles_dsc_resource::is_true"
    )]
    exist: bool,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    in_desired_state: Option<bool>,
}

impl Instance {
    fn desired(&self) -> Result<Desired, String> {
        match (&self.repo, self.exist) {
            (Some(repo), true) => Ok(Desired::Present { repo: repo.clone() }),
            (None, true) => Err("a marketplace to keep added needs its repo".to_owned()),
            (_, false) => Ok(Desired::Absent),
        }
    }

    /// This instance as Claude holds it now.
    fn report(&self, held: Option<Held>, in_desired_state: Option<bool>) -> Self {
        Self {
            name: self.name.clone(),
            exist: held.is_some(),
            repo: held.and_then(|held| held.repo),
            in_desired_state,
        }
    }
}

/// The marketplace Claude holds under `name` now: from its plugin store, or
/// from `claude plugin marketplace list` where the store can't be read.
fn observe(name: &str) -> Result<Option<Held>, String> {
    match recorded(store::contents("known_marketplaces.json").as_deref(), name) {
        Recorded::Read(held) => Ok(held),
        Recorded::Unreadable => listed(name),
    }
}

/// The marketplace `claude plugin marketplace list` reports under `name`.
/// `set` asks this way after its own change, so its check rests on what
/// Claude reports rather than on when it writes the store.
fn listed(name: &str) -> Result<Option<Held>, String> {
    held(
        &claude::run(&["plugin", "marketplace", "list", "--json"])?,
        name,
    )
}

/// The resource: one plugin marketplace, as `Instance` describes.
struct ClaudeMarketplace;

impl Resource for ClaudeMarketplace {
    type Instance = Instance;
    type Error = String;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(observe(&instance.name)?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let desired = instance.desired()?;
        let held = observe(&instance.name)?;
        let current = settled(&desired, held.as_ref());
        Ok(instance.report(held, Some(current)))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let desired = instance.desired()?;
        /* dsc skips `test` for a resource that implements its own pretest,
         * so this runs on every apply: decide from the store, and ask
         * `claude` only to check a change it made. */
        let before = observe(&instance.name)?;
        let commands = commands(&instance.name, &desired, before.as_ref())?;
        if commands.is_empty() {
            return Ok(instance.report(before, None));
        }
        for args in commands {
            claude::run(&args)?;
        }
        let after = listed(&instance.name)?;
        if !settled(&desired, after.as_ref()) {
            return Err(match desired {
                Desired::Present { .. } => format!(
                    "Claude doesn't list the {} marketplace after adding it; check that \
                     its manifest names it so",
                    instance.name
                ),
                Desired::Absent => format!(
                    "Claude still lists the {} marketplace after removing it from user \
                     settings; another scope may declare it",
                    instance.name
                ),
            });
        }
        Ok(instance.report(after, None))
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-claude-marketplace", &ClaudeMarketplace, String::clone)
}
