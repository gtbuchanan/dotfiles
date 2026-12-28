//! `dsc-claude-plugin`: the `Dotfiles/ClaudePlugin` DSC resource, which keeps
//! one of Claude Code's plugins installed at user scope, or uninstalled. dsc
//! runs it per instance as `get`, `test` or `set`, passing the instance as
//! JSON; see dsc-claude-plugin.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_claude_plugin::claude;
use dotfiles_dsc_claude_plugin::error::Error;
use dotfiles_dsc_claude_plugin::plugin::{commands, installed, recorded};
use dotfiles_dsc_claude_plugin::render::render_error;
use dotfiles_dsc_claude_plugin::store::{self, Recorded};
use dotfiles_dsc_resource::Resource;
use serde::{Deserialize, Serialize};
use std::process::ExitCode;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    /// The plugin, as `name@marketplace`.
    plugin: String,
    /// Whether the plugin is kept installed. Reported false while it isn't.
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
    /// This instance as Claude holds it now.
    fn report(&self, installed: bool, in_desired_state: Option<bool>) -> Self {
        Self {
            plugin: self.plugin.clone(),
            exist: installed,
            in_desired_state,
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
        Ok(instance.report(held, Some(held == instance.exist)))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        /* dsc skips `test` for a resource that implements its own pretest,
         * so this runs on every apply: decide from the store, and ask
         * `claude` only to check a change it made. */
        let before = observe(&instance.plugin)?;
        let commands = commands(&instance.plugin, instance.exist, before);
        if commands.is_empty() {
            return Ok(instance.report(before, None));
        }
        for args in commands {
            claude::run(&args)?;
        }
        let after = listed(&instance.plugin)?;
        if after != instance.exist {
            let plugin = instance.plugin.clone();
            return Err(if instance.exist {
                Error::PluginMissingAfterInstall { plugin }
            } else {
                Error::PluginLeftAfterUninstall { plugin }
            });
        }
        Ok(instance.report(after, None))
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-claude-plugin", &ClaudePlugin, render_error)
}
