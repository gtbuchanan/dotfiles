# mise & hk

[mise](https://mise.jdx.dev) is the tool-version / env / task manager
installed on every platform this repo supports. [hk](https://hk.jdx.dev) is
jdx's git-hook lint orchestrator that downstream project repos drive _through_
mise (it resolves hk, pkl, jactionlint, and the linters from mise-managed
tools).

This repo manages mise **installation and activation** on each platform, plus
a Termux-only workaround layer that stands in for mise's tool backends where
the assets they install don't run on bionic. It pins the Termux lint
toolchain (`hk` and `pkl`; see
[hk Toolchain Version Pinning](#hk-toolchain-version-pinning)), but does
**not** pin downstream projects' tool versions — those live in each
project's `mise.toml` (the canonical reference here is `gtbuchanan/tooling`'s
`mise.toml`, which the Termux pins are kept in sync with).

## File Map

| File                                                                                                                                                        | Role                                                                                             |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------ |
| [`home/.chezmoidata/gt.yaml`](../home/.chezmoidata/gt.yaml)                                                                                                 | Pinned `gt` version for every platform (Renovate-tracked)                                        |
| [`home/.chezmoidata/mise.yaml`](../home/.chezmoidata/mise.yaml)                                                                                             | Pinned mise version for the Windows and Linux installs (Renovate-tracked)                        |
| [`home/.chezmoidata/pkl.yaml`](../home/.chezmoidata/pkl.yaml)                                                                                               | Pinned `pkl` version for the Termux install (Renovate-tracked)                                   |
| [`home/.chezmoiexternal.yaml.tmpl`](../home/.chezmoiexternal.yaml.tmpl)                                                                                     | `mise-guide` skill archive → `~/.agents/skills/mise-guide/`; Termux `hk` binary, checksum-pinned |
| [`home/.chezmoiignore`](../home/.chezmoiignore)                                                                                                             | Gates the android scripts to Termux only                                                         |
| [`home/.chezmoiscripts/android/run_onchange_after_install-pkl.sh.tmpl`](../home/.chezmoiscripts/android/run_onchange_after_install-pkl.sh.tmpl)             | Termux out-of-band `pkl` install                                                                 |
| [`home/.chezmoiscripts/android/run_onchange_after_seed-hk-pkl-cache.sh.tmpl`](../home/.chezmoiscripts/android/run_onchange_after_seed-hk-pkl-cache.sh.tmpl) | Fills pklr's cache for this repo's `hk.pkl` through the launcher                                 |
| [`home/.chezmoiscripts/android/run_onchange_before.sh.tmpl`](../home/.chezmoiscripts/android/run_onchange_before.sh.tmpl)                                   | Termux mise + native-bionic linters (`pkg`)                                                      |
| [`home/.chezmoiscripts/darwin/run_onchange_before.sh.tmpl`](../home/.chezmoiscripts/darwin/run_onchange_before.sh.tmpl)                                     | macOS mise install (Homebrew formula)                                                            |
| [`home/.chezmoiscripts/linux/run_onchange_before_install-mise.sh.tmpl`](../home/.chezmoiscripts/linux/run_onchange_before_install-mise.sh.tmpl)             | Linux pinned mise install (download + SHA256 verify)                                             |
| [`home/.chezmoiscripts/windows/run_onchange_before_install-mise.ps1.tmpl`](../home/.chezmoiscripts/windows/run_onchange_before_install-mise.ps1.tmpl)       | Windows pinned mise install (download + SHA256 verify)                                           |
| [`home/.chezmoitemplates/mise-install`](../home/.chezmoitemplates/mise-install)                                                                             | Shared body of the per-platform global-tool install script                                       |
| [`home/dot_bashrc.tmpl`](../home/dot_bashrc.tmpl)                                                                                                           | `mise activate bash` (interactive)                                                               |
| [`home/dot_config/mise/conf.d/`](../home/dot_config/mise/conf.d)                                                                                            | Global mise config fragments, gated per-platform by their own ignore                             |
| [`home/dot_config/powershell/profile.d/15-mise.ps1`](../home/dot_config/powershell/profile.d/15-mise.ps1)                                                   | `mise activate pwsh`                                                                             |
| [`crates/hk`](../crates/hk)                                                                                                                                 | Termux `hk` launcher: pinned binary, CA bundle, pklr cache fill                                  |
| [`home/dot_profile.tmpl`](../home/dot_profile.tmpl)                                                                                                         | Shims dir on PATH (non-interactive)                                                              |
| [`home/winget.yaml.tmpl`](../home/winget.yaml.tmpl)                                                                                                         | Shims-dir PATH entry; removes the superseded winget mise package                                 |

## mise Installation Per Platform

| Platform         | Source                  | mise binary     | Resolution path                      |
| ---------------- | ----------------------- | --------------- | ------------------------------------ |
| Windows          | pinned release `.zip`   | `~/.local/bin`  | shims at `%LOCALAPPDATA%\mise\shims` |
| Linux            | pinned release binary   | `~/.local/bin`  | `mise activate` / shims              |
| macOS            | Homebrew formula `mise` | Homebrew prefix | `mise activate` / shims              |
| Android (Termux) | `pkg install mise`      | Termux prefix   | `mise activate` / shims              |

On Windows the winget config also appends `%LOCALAPPDATA%\mise\shims` to the
**user** PATH (the `miseShimsPath` xScript resource), so mise-managed tools
resolve even in non-interactive contexts that never run `mise activate`.

Windows and Linux pin mise itself. macOS and Termux take whatever their
package manager currently has, which tracks upstream closely enough to need no
pin. winget does not: its `jdx.mise` manifest sat six releases and eight days
behind, long enough for a setting to ship upstream and stay unreachable on the
platform that wanted it. Linux had the opposite problem: `mise.run` installed
the latest build once and nothing upgraded it, so a host kept the build it was
set up with. So the version lives in
[`.chezmoidata/mise.yaml`](../home/.chezmoidata/mise.yaml) with a `renovate:`
| [`home/.chezmoidata/pkl.yaml`](../home/.chezmoidata/pkl.yaml) | Pinned `pkl` version for the Termux install (Renovate-tracked) |
annotation, and each platform's `run_onchange_before_install-mise` script
fetches that release and verifies it against the SHA256 the release publishes
per asset. A version bump changes the rendered script, so the next apply
re-runs it.

On Linux,
[`run_onchange_before_install-mise.sh.tmpl`](../home/.chezmoiscripts/linux/run_onchange_before_install-mise.sh.tmpl)
takes the bare binary, the only file it needs. On Windows,
[`run_onchange_before_install-mise.ps1.tmpl`](../home/.chezmoiscripts/windows/run_onchange_before_install-mise.ps1.tmpl)
takes the `.zip` rather than the bare `.exe`, because only the
archive carries `mise-shim.exe`: absent that, mise warns and drops from the
default `exe` shim mode to writing batch shims instead. The winget manifest
carries an `Ensure: Absent` entry for `jdx.mise` so a host provisioned before
the switch drops its old copy rather than leaving two on PATH.

The pin is what makes `min_version` in a project `mise.toml` enforceable: with
winget supplying the binary, a floor the repo declared could sit above
anything installable.

## mise Shell Activation

Interactive shells run `mise activate`, which prepends the **real** tool paths
(not the shims) ahead of everything, so mise-pinned versions win over
system/Homebrew copies:

- bash — [`dot_bashrc.tmpl`](../home/dot_bashrc.tmpl): `eval "$(mise activate bash)"`
- PowerShell — [`15-mise.ps1`](../home/dot_config/powershell/profile.d/15-mise.ps1): `mise activate pwsh | … | Invoke-Expression`

Activation runs **ahead of every tool the shell initializes** — the prompt,
completion generators, shell-integration hooks. Each of those resolves a binary
at load time, so a mise-managed tool activated afterwards would have its init
run against whatever copy the system supplies, leaving the pinned version to
take over only for later interactive calls. In PowerShell that ordering is what
the `profile.d` numeric prefixes encode; in bash it is the position of the
activation block within `.bashrc`.

Non-interactive POSIX contexts don't run `mise activate`, so
[`dot_profile.tmpl`](../home/dot_profile.tmpl) instead prepends the
`~/.local/share/mise/shims` directory to PATH (last, so it still outranks
system tools). Windows covers the same gap via the user-PATH shims entry
above.

A wrapper named after a mise-managed tool has to outrank the install directory
as well, which no profile can do: hook-env rebuilds PATH from the copy mise
captured at activation, dropping anything prepended after it.
[`conf.d/wrappers.toml`](../home/dot_config/mise/conf.d/wrappers.toml) does it
from mise's own config instead.

## Global mise Config Fragments

The repo-managed global config is a set of fragments under
[`dot_config/mise/conf.d/`](../home/dot_config/mise/conf.d), not a single
`config.toml`. mise loads every non-hidden `.toml` in that directory
alphabetically, below `~/.config/mise/config.toml` in precedence, which leaves
the plain config file free for anything hand-written on a host.

| Fragment                                                                            | Active on       | Holds                                                                            |
| ----------------------------------------------------------------------------------- | --------------- | -------------------------------------------------------------------------------- |
| [`cf.toml`](../home/dot_config/mise/conf.d/cf.toml)                                 | Windows, macOS  | The `npm:cf` pin, Cloudflare's CLI, which needs node already on PATH             |
| [`delta.toml`](../home/dot_config/mise/conf.d/delta.toml)                           | every host      | The `delta` pin (Termux uses `pkg`)                                              |
| [`disable-tools.toml.tmpl`](../home/dot_config/mise/conf.d/disable-tools.toml.tmpl) | every host      | Every host's `disable_tools`, Termux's workarounds included                      |
| [`fzf.toml`](../home/dot_config/mise/conf.d/fzf.toml)                               | every host      | The `fzf` pin (Termux uses `pkg`)                                                |
| [`gh.toml`](../home/dot_config/mise/conf.d/gh.toml)                                 | every host      | The `gh` pin (Termux uses `pkg`), and mise's GitHub token                        |
| [`gt.toml.tmpl`](../home/dot_config/mise/conf.d/gt.toml.tmpl)                       | every host      | The `gt` pin, rendered from `.chezmoidata/gt.yaml` (Termux installs out of band) |
| [`home-assistant.toml`](../home/dot_config/mise/conf.d/home-assistant.toml)         | personal hosts  | The `pipx:homeassistant-cli` pin                                                 |
| [`jq.toml`](../home/dot_config/mise/conf.d/jq.toml)                                 | every host      | The `jq` pin (Termux uses `pkg`)                                                 |
| [`loki.toml`](../home/dot_config/mise/conf.d/loki.toml)                             | personal Termux | The `loki-logcli` pin                                                            |
| [`m365.toml`](../home/dot_config/mise/conf.d/m365.toml)                             | ewn Windows     | The `npm:@pnp/cli-microsoft365` pin, with keytar's build approved                |
| [`prometheus.toml`](../home/dot_config/mise/conf.d/prometheus.toml)                 | personal Termux | The `promtool` pin                                                               |
| [`release-age.toml`](../home/dot_config/mise/conf.d/release-age.toml)               | every host      | The `minimum_release_age` quarantine                                             |
| [`ripgrep.toml`](../home/dot_config/mise/conf.d/ripgrep.toml)                       | every host      | The `ripgrep` pin (Termux uses `pkg`)                                            |
| [`starship.toml`](../home/dot_config/mise/conf.d/starship.toml)                     | every host      | The `starship` pin (Termux uses `pkg`)                                           |
| [`termux.toml`](../home/dot_config/mise/conf.d/termux.toml)                         | android         | `os = "linux"`, and the invariant-globalization env PowerShell needs             |
| [`tweakcc.toml`](../home/dot_config/mise/conf.d/tweakcc.toml)                       | Windows         | The `npm:tweakcc` pin, which `claude-configure` installs and runs                |
| [`uv.toml`](../home/dot_config/mise/conf.d/uv.toml)                                 | every host      | uv, the engine mise's `pipx:` backend installs via                               |
| [`worktrunk.toml`](../home/dot_config/mise/conf.d/worktrunk.toml)                   | every host      | The `worktrunk` pin                                                              |
| [`wrappers.toml`](../home/dot_config/mise/conf.d/wrappers.toml)                     | every host      | `~/.local/bin/wrappers` ahead of the tool paths                                  |

**Dev toolchains stay out of the global namespace** on every platform. mise's
`core`/`aqua` backends install them cleanly, so each project's `mise.toml`
drives those versions.

What belongs here instead is the user-facing application — hass-cli, starship —
which no project `mise.toml` would ever pin and which therefore shadows nothing
downstream. The reason to pin one here rather than leave it to winget, Homebrew,
apt, or a piped installer is that those resolve to whatever is current at
install time: no version is recorded, Renovate has nothing to read, and the
[release-age quarantine](#global-mise-release-age-quarantine) never applies. A
pin in this directory gets all three. Since each fragment is one tool, keep the
rationale that is specific to that tool in it and leave the shared reasoning
here.

The split into fragments is what keeps them **plain TOML instead of chezmoi
templates**, and that is the point of the layout. Renovate's own `mise` manager
parses these files and resolves both the `pipx:` (PyPI) and `core` datasources,
so no version here needs a hand-written `# renovate:` annotation or a custom
regex manager. Go template directives would make a file unparseable and push it
back onto one. So the per-host split stays out of the pins: a tool gated by
platform alone names its platforms in its own `os` option, and one gated by
host type is disabled in
[`disable-tools.toml.tmpl`](../home/dot_config/mise/conf.d/disable-tools.toml.tmpl),
which holds no versions for Renovate to read. Every host deploys every pin, so
one shared `mise.lock` matches all of them. Only `termux.toml` and
`sshd.toml`, which carry settings and hooks rather than pins, are left out
by [`conf.d/.chezmoiignore`](../home/dot_config/mise/conf.d/.chezmoiignore).

`disable_tools` also applies to project configs on the host, so it suits a
tool no project would pin. mise does not merge the key across fragments: a
second fragment setting it would replace the template's list, Termux's
entries with it.

`gt.toml.tmpl` is the one exception. It installs through the `forgejo`
backend, which Renovate's mise manager can't resolve, so plain TOML would buy
nothing. It renders its version from
[`.chezmoidata/gt.yaml`](../home/.chezmoidata/gt.yaml), the `renovate:`-annotated
pin the Termux install reads too.

The manager needs one nudge to find them: its built-in patterns key on a literal
`.config/mise/conf.d`, which the chezmoi `dot_config` source path doesn't match,
so [`renovate.json`](../.github/renovate.json) adds a pattern for this
directory. `managerFilePatterns` is additive, so the repo's own `.config/mise.toml` keeps
matching by default.

## Installing the Global mise Tools

A `conf.d` fragment records a pin; it does not install anything. `mise activate`
doesn't close that gap either — it adds paths for tools that are already
installed and passes over one that is merely pinned, which `mise ls` reports as
`(missing)`. Left there, a tool would arrive only when something called its shim
and `not_found_auto_install` fetched it, and the caller waits out the download.
That is survivable for a command typed on demand and not for one the shell
resolves while starting up.

So a `run_after_mise-install` script per platform — `.sh.tmpl` on Linux, macOS,
and Termux over the shared
[`mise-install`](../home/.chezmoitemplates/mise-install) body, `.ps1` on
Windows — runs `mise -C "$HOME" install` at the end of every apply. `$HOME`
keeps the global config the only thing in scope, since the same command inside a
project would install that project's toolchain too.

It converges on every apply rather than firing on a change, because a tool can
go missing for reasons no pin records: an install directory pruned, a version
removed by hand, a machine restored from a backup that skipped it. Where
everything is present it costs a no-op.

## Global mise Release-Age Quarantine

[`release-age.toml`](../home/dot_config/mise/conf.d/release-age.toml) sets
`minimum_release_age` for the global namespace, matching the window the shared
Renovate preset waits before proposing a bump. It reaches further than the other
fragments: settings merge across every config mise loads, so this becomes the
floor for any project on the host that doesn't set its own value.

It only governs how mise **resolves** a spec, which makes it the backstop rather
than the primary control — a fuzzy or `latest` spec waits the window out, while
an exact pin installs immediately, because the pin has already been through
Renovate's own quarantine. Global npm packages rely on that quarantine alone:
`pnpm add -g` runs outside this repo's workspace, so `minimumReleaseAge` in
[`pnpm-workspace.yaml`](../pnpm-workspace.yaml) governs only the repo's own
dev dependencies, and pnpm records an exact-version exclusion in its global
workspace when a catalog pin is still inside pnpm's window. The out-of-band
installs rely on the `# renovate:` annotations in
[`.chezmoidata`](../home/.chezmoidata).

## Global mise Config Termux Fragment

Termux-native mise detects `android/arm64`, for which few tools publish an
asset, and `mise install` re-locks for that platform and fails on any pinned
tool without one. The fragment sets `os = "linux"`, so mise locks, verifies
and installs linux-arm64 assets, the entries every other arm64 host records.
Those assets run on bionic only when static, and even then can fail: Android's
seccomp filter kills some, and stock Go builds find neither a resolver nor a CA
bundle under `/etc`. The android entries in
[`disable-tools.toml.tmpl`](../home/dot_config/mise/conf.d/disable-tools.toml.tmpl)
disable the tools whose linux asset fails, or that Termux packages natively anyway. Most are then
supplied from PATH instead, either native `pkg` builds or out-of-band release
fetches (below). The exception is `powershell`, which gets no replacement: its
only consumer, the psscriptanalyzer hk step, isn't run on Termux.

Each disabled tool's rationale lives beside its own `disable_tools` entry —
keep that as the source of truth and update it when a tool's Android story
changes.

## hk Pre-Commit Toolchain on Termux

Downstream repos run hk for pre-commit linting; on normal platforms mise
installs hk and the linters it drives from their own backends. On Termux the
linux assets those backends pick don't all run (see above), so the toolchain
is reconstructed from two install
routes, both landing wrappers/symlinks in `~/.local/bin`:

- **Native bionic builds from `pkg`** — tools Termux already packages are
  installed by
  [`run_onchange_before.sh`](../home/.chezmoiscripts/android/run_onchange_before.sh.tmpl)
  and resolved from PATH (they're in `disable_tools`).
- **Out-of-band release fetches** — tools with no Termux package are fetched
  by a chezmoi external where the release binary runs as downloaded, and by
  their own `run_onchange_after_install-*` script where it needs patching
  after download, so a version bump re-fires only the affected install:
  - `hk` is a static musl binary that runs as-is, so a chezmoi external in
    [`.chezmoiexternal.yaml.tmpl`](../home/.chezmoiexternal.yaml.tmpl) fetches
    it with its checksum pinned. pkl can't be exec'd directly on bionic, so
    [`install-pkl.sh`](../home/.chezmoiscripts/android/run_onchange_after_install-pkl.sh.tmpl)
    runs `grun -c` to patch its ELF interpreter and writes a wrapper that
    launches it through `grun` (provided by the `claude-code-termux` package;
    see [`claude-code.md`](claude-code.md)). hk stays native rather than taking the
    glibc build through `grun` too: `grun` unsets `LD_PRELOAD`, and hk runs
    every step as a child process, so losing termux-exec's shebang rewriting
    there breaks each step that runs a `#!/usr/bin/env` script. hk's own
    wrapper only names Termux's CA bundle in `SSL_CERT_FILE`, which its
    embedded Pkl evaluator needs. hk evaluates Pkl in-process and never invokes
    pkl; pkl is installed for `gtbuchanan/tooling`, which calls it directly to
    author the hk-config package.

    That evaluator fetches each `package://` import over HTTPS the first time
    it evaluates a config, which the musl binary can't do on bionic: it
    resolves names through `/etc/resolv.conf`, which Android has no equivalent
    of. Evaluation succeeds against pklr's package cache and fails cold, so
    when hk exits nonzero and `hk validate` names a package fetch, the
    [`hk` launcher](../crates/hk) validates once more under proot, with the
    package's host and each host curl follows its redirects to in a hosts
    file, then reruns the command. A config that fails to load runs no steps,
    so the rerun repeats nothing. pklr names one missing package per
    evaluation, so the launcher repeats this for a few rounds, and gives each
    validation two minutes before failing rather than hanging a commit.
    proot slows each process it runs, which on a commit is every step, so
    only those validations run under it.
    [`seed-hk-pkl-cache.sh`](../home/.chezmoiscripts/android/run_onchange_after_seed-hk-pkl-cache.sh.tmpl)
    validates this repo through the launcher at apply time, so the next
    commit doesn't wait on the fetch. It renders `hk.pkl`'s `package://`
    imports into itself as its `run_onchange` trigger, so bumping hk or
    hk-config there re-runs it with no second copy of either version.

    Termux's own `hk` package is built for bionic, so it resolves names and
    finds the CA bundle without any of this. It can't replace the pinned
    binary: hk must match the hk version a repo's `hk.pkl` amends and its
    hk-config import is built against, and the package follows Termux's
    release cadence rather than each repo's pin. A newer hk rejects an older
    config with
    `Expected value of type Config#Step, but got type Config#Step`.

The full per-tool breakdown (which backend fails and why each tool takes the
route it does) lives beside each android entry in
[`conf.d/disable-tools.toml.tmpl`](../home/dot_config/mise/conf.d/disable-tools.toml.tmpl).

## hk Toolchain Version Pinning

The out-of-band Termux installs are pinned where their install reads them:

- hk — the release URL and its SHA-256 in
  [`.chezmoiexternal.yaml.tmpl`](../home/.chezmoiexternal.yaml.tmpl), which
  Renovate's `github-release-attachments` manager moves together.
- [`pkl.yaml`](../home/.chezmoidata/pkl.yaml) — `pkl_version`, carrying a
  `renovate:` annotation (datasource `github-releases`), embedded in the
  rendered `run_onchange` script so a bump re-fires it.

Both are kept in sync with `gtbuchanan/tooling`'s `mise.toml` so local Termux
hk runs match what CI installs through mise.

jactionlint, which hk runs as a workflow-lint step, needs no pin here: mise
installs it on Termux from each repo's own pin, as it does everywhere else.

## mise Skill

The `mise-guide` skill ships as a chezmoi external archive and is deployed to
`~/.agents/skills/mise-guide/`. See [`agent-config.md`](agent-config.md) for
the skill deploy path shared by every tool.

## mise Bootstrap as a chezmoi Replacement

`mise bootstrap`, the converging machine provisioner mise grew over its 2026
releases, overlaps chezmoi's job enough to raise the question of whether it
could replace it here. Re-evaluated 2026-11 against mise 2026.11.9: **no.**
Keep chezmoi as the file-deployment layer.

The file-deployment half of `[dotfiles]` now covers most of what this repo asks
of chezmoi. Each of these was confirmed with `mise dot apply` on Termux against
a throwaway `HOME`; Windows behavior comes from the docs alone:

- **Permissions.** A `copy`, `template` or `content` entry takes
  `permissions = "0600"`, enough for
  [`private_dot_ssh`](../home/private_dot_ssh). Windows ignores the key, and
  there is no read-only flag to stand in for `readonly_`.
- **Prompted, persisted per-host data.** A `[vars.<name>]` entry with `prompt`
  is asked by `mise vars prompt` or `mise bootstrap --prompt-vars` and saved to
  `$MISE_STATE_DIR/vars.toml`, which covers `promptChoiceOnce` for `hosttype`.
  Templates read the answer, but an entry's `variants` select only by OS,
  architecture or mise profile, so `hosttype` would have to become a profile
  (`-E ewn --save-env`) to gate whole files.
- **Structured merges.** An edit entry keyed `<target>/<id>` with
  `merge = true` owns only the keys in its source, for JSON, JSONC, TOML, YAML
  and INI. JSONC keeps the target's comments and trailing commas. That inverts
  the VS Code [`modify_settings.json`](../home/dot_config/Code/User) template,
  which renders the whole file and carries over the few keys VS Code writes,
  and it fits that file better. A merge never deletes a key dropped from the
  source, and it replaces arrays rather than merging them. The kdiff3rc
  `chezmoi_modify_manager` scripts map onto `format = "ini"` with
  `template = "tera"`: it rewrites only owned values, keeps KDiff3's
  unspaced `=` and backslash escapes byte for byte, and leaves
  `RecentAFiles` and `[MainWindow]` alone without needing `ignore` rules.
- **OS detection on Termux.** Tera's `os()` reports `android`, so templates can
  branch on it the way they branch on `.chezmoi.os`.

What bootstrap brings beyond file deployment is unchanged: system-level
convergence (`[bootstrap.packages]`, `[bootstrap.services]`, systemd units,
launchd agents, `[bootstrap.settings.macos]`), `[bootstrap.repos]` for the
`type: git` entries in
[`.chezmoiexternal.yaml.tmpl`](../home/.chezmoiexternal.yaml.tmpl), a dotfile
history with undo, `mise bootstrap plan`, and `mise bootstrap remote`.

What blocks it for this repo:

| Gap                                                                                                                                                            | Dependency here                                                                                                                                                                                                                                                      |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Hooks and the `bootstrap` task run on every invocation and must be idempotent. Nothing re-runs a command when the content it depends on changes.               | The `run_onchange_*` scripts under [`.chezmoiscripts/`](../home/.chezmoiscripts), which each would need a stamp file of its own.                                                                                                                                     |
| No archive or single-file externals; a `[bootstrap.repos]` entry clones git and nothing else.                                                                  | The `type: archive` and `type: file` externals (agent skills, vim-plug, PowerShellEditorServices).                                                                                                                                                                   |
| Tera has no include across files. `read_file()` inserts another file without rendering it.                                                                     | [`.chezmoitemplates/`](../home/.chezmoitemplates), whose partials render into several outputs each.                                                                                                                                                                  |
| Windows configuration stops at packages. Bootstrap settings plugins (experimental since 2026.11.8) give OS settings a home, but only macOS ships one built in. | [`winget.yaml.tmpl`](../home/winget.yaml.tmpl) beyond its `WinGetPackage` resources: VS Code extensions, PowerShell modules, scripts, environment variables, services, and the Developer Mode, Explorer, Taskbar, dark-mode, PowerToys and scheduled-task resources. |
| No Termux `pkg` package manager in `[bootstrap.packages]`.                                                                                                     | [`run_onchange_before.sh.tmpl`](../home/.chezmoiscripts/android/run_onchange_before.sh.tmpl) and the `disable_tools` replacements it installs.                                                                                                                       |

Migration would also mean porting every `*.tmpl` from Go `text/template` to
Tera, whose v1 helpers mise removes in 2027.4.0.

Maturity weighs in too, for a repo that has to work on every platform above.
Bootstrap renames its own parts as it grows (`[bootstrap.macos]` moved under
`[bootstrap.settings.macos]` in 2026.11.8), and a feature still has to clear
the 3-day release-age window before this repo can pin the version carrying it,
so `min_version` in a project `mise.toml` is what a newly adopted one collides
with first.

Re-evaluate if any of these lands:

- a hook or task trigger keyed to a content hash, which every
  `run_onchange_*` script needs before provisioning could move;
- archive externals in `[bootstrap.repos]` or a sibling section; or
- a Windows settings plugin, or a built-in Windows section, covering the OS
  settings in `winget.yaml.tmpl`.

A narrower question stays open: moving only the _provisioning_ half (the
`run_onchange_*` scripts and `winget.yaml.tmpl`) into `mise bootstrap` while
chezmoi keeps deploying files. That doesn't pay off today either, because the
missing content-hash trigger is exactly what those scripts rely on, and this
repo's provisioning is concentrated in Windows winget and the Termux backend
workarounds above, the two areas bootstrap serves least well.
