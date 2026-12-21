# dsc-claude-plugin

The `Dotfiles/ClaudeMarketplace` and `Dotfiles/ClaudePlugin` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resources. They keep Claude Code's user-scope plugin marketplaces and plugins as declared, or removed. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

## Manifests and binaries

Each resource has its own binary and manifest: `dsc-claude-marketplace` with `dsc-claude-marketplace.dsc.resource.json`, and `dsc-claude-plugin` with `dsc-claude-plugin.dsc.resource.json`. `install:binaries` installs them side by side, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

Each manifest's embedded schema and the `Instance` struct in its binary describe the same properties, so a change to one needs the other. The structs reject unknown properties. `set` declares `handlesExist` and `implementsPretest`: it runs `claude` only when the instance isn't held as declared.

## ClaudeMarketplace instance properties

1. `name` (required) is the name the marketplace's own manifest gives it, which Claude lists it under.
1. `repo` is the GitHub repository it's added from, as `owner/repo`. It's required unless `_exist` is false.
1. `_exist` defaults to true. `false` keeps the marketplace removed, and ignores `repo`.

A marketplace is current when Claude lists it under `name`, added from `repo`. GitHub ignores case in repository names, so a `repo` that differs only in case still matches. `set` runs `claude plugin marketplace add` or `claude plugin marketplace remove` at user scope. It fails when `add` lists the marketplace under a name other than `name`.

`set` won't replace a marketplace added from another source: it fails, naming that source. Claude uninstalls a marketplace's plugins when it's removed, including plugins no instance declares, so the switch is left to a person.

## ClaudePlugin instance properties

1. `plugin` (required) is the plugin, as `name@marketplace`.
1. `_exist` defaults to true. `false` keeps the plugin uninstalled.

A plugin is current when Claude lists it installed at user scope. `set` runs `claude plugin install` or `claude plugin uninstall` at user scope. It doesn't pass `--yes`, so a plugin that runs a command its marketplace declares fails to install rather than being approved unseen. Whether a plugin is enabled is left to Claude's settings.

A plugin from a marketplace other than Claude's official one needs that marketplace added first, so its instance declares `dependsOn` on the marketplace's.

## Plugin resource rules

1. Each operation reads Claude's plugin store, `plugins` under `CLAUDE_CONFIG_DIR` (unless empty) or else `~/.claude`, since starting `claude` costs most of a second per instance: the plugin resource `installed_plugins.json`, the marketplace resource `known_marketplaces.json`. The format is Claude's own and undocumented, so where the file is missing, isn't JSON, or holds a shape the resource doesn't know (for plugins, a format version other than 2; for marketplaces, the entry asked for), they read `claude plugin list --json` or `claude plugin marketplace list --json` instead. dsc runs `set` without `test` first on every apply, so `set` decides from the store too, and reads the listing only after running `claude`, so its check never depends on when Claude writes the store.
1. A marketplace or plugin no instance names stays as a person left it.
1. Claude's settings declare the same things: `extraKnownMarketplaces` holds a marketplace and `enabledPlugins` a plugin, and `add`, `remove`, `install` and `uninstall` edit them. Where chezmoi manages those settings, retire a marketplace or plugin in one change: drop it from the settings template and set `_exist` false on its instance. If they disagree, chezmoi restores what the resource removed and the next apply removes it again.

## Plugin resource limitations

1. The marketplace listing doesn't say which settings scope declares a marketplace, so one a project declares in the directory dsc runs from counts as added.
1. A plugin installed at project scope reads as not installed, and installing it at user scope may then fail the check that follows.

## Platform behavior

They find `claude` on PATH as `which` resolves it, so a `claude.exe` serves on Windows. Each starts `claude` in a process group of its own: on Android, `claude` can signal its whole group as it exits, which would take the resource and dsc with it.
