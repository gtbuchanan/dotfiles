//! `dsc-claude-marketplace`: the `Dotfiles/ClaudeMarketplace` DSC resource,
//! which keeps one of Claude Code's plugin marketplaces added from a GitHub
//! repository, or removed. dsc runs it per instance as `get`, `test` or
//! `set`, passing the instance as JSON. `dsc-claude-marketplace manifest`
//! prints the resource manifest dsc discovers it by.

use dotfiles_dsc_claude_plugin::claude;
use dotfiles_dsc_claude_plugin::error::Error;
use dotfiles_dsc_claude_plugin::marketplace::{Desired, Held, commands, held, recorded, settled};
use dotfiles_dsc_claude_plugin::store::{self, Recorded};
use dotfiles_dsc_resource::{Exist, InDesiredState, Manifest, Resource};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::process::ExitCode;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(
    title = "ClaudeMarketplace",
    extend(
        "if" = {"properties": {"_exist": {"const": false}}, "required": ["_exist"]},
        "else" = {"required": ["repo"]},
    )
)]
struct Instance {
    /// The name the marketplace's own manifest gives it, which Claude lists
    /// it under.
    #[schemars(length(min = 1))]
    name: String,
    /// The GitHub repository it is added from, as owner/repo, required
    /// unless _exist is false. Reported as Claude holds it now, and current
    /// when it differs from the one Claude holds only in case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^[^/\s]+/[^/\s]+$"))]
    repo: Option<String>,
    /// Whether the marketplace is kept added. Reported false while it isn't.
    #[serde(rename = "_exist", default, skip_serializing_if = "Exist::is_true")]
    exist: Exist,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    in_desired_state: Option<InDesiredState>,
}

impl Instance {
    fn desired(&self) -> Result<Desired, Error> {
        match (&self.repo, self.exist.0) {
            (Some(repo), true) => Ok(Desired::Present { repo: repo.clone() }),
            (None, true) => Err(Error::NoRepo),
            (_, false) => Ok(Desired::Absent),
        }
    }

    /// This instance as Claude holds it now.
    fn report(&self, held: Option<Held>, in_desired_state: Option<bool>) -> Self {
        Self {
            name: self.name.clone(),
            exist: Exist(held.is_some()),
            repo: held.and_then(|held| held.repo),
            in_desired_state: in_desired_state.map(InDesiredState),
        }
    }
}

/// The marketplace Claude holds under `name` now: from its plugin store, or
/// from `claude plugin marketplace list` where the store can't be read.
fn observe(name: &str) -> Result<Option<Held>, Error> {
    match recorded(store::contents("known_marketplaces.json").as_deref(), name) {
        Recorded::Read(held) => Ok(held),
        Recorded::Unreadable => listed(name),
    }
}

/// The marketplace `claude plugin marketplace list` reports under `name`.
/// `set` asks this way after its own change, so its check rests on what
/// Claude reports rather than on when it writes the store.
fn listed(name: &str) -> Result<Option<Held>, Error> {
    held(
        &claude::run(&["plugin", "marketplace", "list", "--json"])?,
        name,
    )
}

/// The resource: one plugin marketplace, as `Instance` describes.
struct ClaudeMarketplace;

impl Resource for ClaudeMarketplace {
    type Instance = Instance;
    type Error = Error;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        Ok(instance.report(observe(&instance.name)?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, Error> {
        let desired = instance.desired()?;
        let held = observe(&instance.name)?;
        let current = settled(&desired, held.as_ref());
        Ok(instance.report(held, Some(current)))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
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
            let name = instance.name.clone();
            return Err(match desired {
                Desired::Present { .. } => Error::MarketplaceMissingAfterAdd { name },
                Desired::Absent => Error::MarketplaceLeftAfterRemove { name },
            });
        }
        Ok(instance.report(after, None))
    }
}

impl Manifest for ClaudeMarketplace {
    const TYPE: &'static str = "Dotfiles/ClaudeMarketplace";
    const DESCRIPTION: &'static str = "One of Claude Code's plugin marketplaces, added at user scope from a GitHub repository through claude plugin marketplace add when Claude doesn't list it, or, where _exist is false, removed through claude plugin marketplace remove when it does. One added from another source is reported, not replaced.";
    const HANDLES_EXIST: bool = true;
    const IMPLEMENTS_PRETEST: bool = true;
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run_with_manifest(
        "dsc-claude-marketplace",
        env!("CARGO_PKG_VERSION"),
        &ClaudeMarketplace,
        dotfiles_dsc_resource::render_chain,
    )
}
