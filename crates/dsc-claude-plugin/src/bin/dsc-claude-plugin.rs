//! `dsc-claude-plugin`: the `Dotfiles/ClaudePlugin` DSC resource, which keeps
//! one of Claude Code's plugins installed at user scope, or uninstalled. dsc
//! runs it per instance as `get`, `test` or `set`, passing the instance as
//! JSON. `dsc-claude-plugin manifest` prints the resource manifest dsc
//! discovers it by.

use dotfiles_dsc_claude_plugin::claude;
use dotfiles_dsc_claude_plugin::error::Error;
use dotfiles_dsc_claude_plugin::plugin::{commands, installed, recorded};
use dotfiles_dsc_claude_plugin::store::{self, Recorded};
use dotfiles_dsc_resource::{Exist, InDesiredState, Manifest, Resource};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::process::ExitCode;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "ClaudePlugin")]
struct Instance {
    /// The plugin, as name@marketplace.
    #[schemars(regex(pattern = r"^[^@\s]+@[^@\s]+$"))]
    plugin: String,
    /// Whether the plugin is kept installed. Reported false while it isn't.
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
    /// This instance as Claude holds it now.
    fn report(&self, installed: bool, in_desired_state: Option<bool>) -> Self {
        Self {
            plugin: self.plugin.clone(),
            exist: Exist(installed),
            in_desired_state: in_desired_state.map(InDesiredState),
        }
    }
}

/// Whether Claude has `plugin` installed at user scope now: from its plugin
/// store, or from `claude plugin list` where the store can't be read.
fn observe(plugin: &str) -> Result<bool, Error> {
    match recorded(store::contents("installed_plugins.json").as_deref(), plugin) {
        Recorded::Read(installed) => Ok(installed),
        Recorded::Unreadable => listed(plugin),
    }
}

/// Whether `claude plugin list` reports `plugin` installed at user scope.
/// `set` asks this way after its own change, so its check rests on what
/// Claude reports rather than on when it writes the store.
fn listed(plugin: &str) -> Result<bool, Error> {
    installed(&claude::run(&["plugin", "list", "--json"])?, plugin)
}

/// The resource: one plugin, as `Instance` describes.
struct ClaudePlugin;

impl Resource for ClaudePlugin {
    type Instance = Instance;
    type Error = Error;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        Ok(instance.report(observe(&instance.plugin)?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, Error> {
        let held = observe(&instance.plugin)?;
        Ok(instance.report(held, Some(held == instance.exist.0)))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        /* dsc skips `test` for a resource that implements its own pretest,
         * so this runs on every apply: decide from the store, and ask
         * `claude` only to check a change it made. */
        let before = observe(&instance.plugin)?;
        let commands = commands(&instance.plugin, instance.exist.0, before);
        if commands.is_empty() {
            return Ok(instance.report(before, None));
        }
        for args in commands {
            claude::run(&args)?;
        }
        let after = listed(&instance.plugin)?;
        if after != instance.exist.0 {
            let plugin = instance.plugin.clone();
            return Err(if instance.exist.0 {
                Error::PluginMissingAfterInstall { plugin }
            } else {
                Error::PluginLeftAfterUninstall { plugin }
            });
        }
        Ok(instance.report(after, None))
    }
}

impl Manifest for ClaudePlugin {
    const TYPE: &'static str = "Dotfiles/ClaudePlugin";
    const DESCRIPTION: &'static str = "One of Claude Code's plugins, installed at user scope through claude plugin install when it isn't, or, where _exist is false, uninstalled through claude plugin uninstall when it is. Whether it's enabled is left to Claude's settings.";
    const HANDLES_EXIST: bool = true;
    const IMPLEMENTS_PRETEST: bool = true;
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run_with_manifest(
        "dsc-claude-plugin",
        env!("CARGO_PKG_VERSION"),
        &ClaudePlugin,
        dotfiles_dsc_resource::render_chain,
    )
}
