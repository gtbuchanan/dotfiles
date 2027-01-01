# mise & hk

[mise](https://mise.jdx.dev) is the tool-version / env / task manager
installed on every platform this repo supports. [hk](https://hk.jdx.dev) is
jdx's git-hook lint orchestrator that downstream project repos drive _through_
mise (it resolves hk, pkl, arbitre, and the linters from mise-managed
tools).

This repo manages mise **installation and activation** on each platform, plus
a Termux-only workaround layer that stands in for mise's tool backends where
the assets they install don't run on bionic. It pins Termux's `pkl` (see
[hk Toolchain Version Pinning](#hk-toolchain-version-pinning)), but does
**not** pin downstream projects' tool versions — those live in each
project's `mise.toml` (the canonical reference here is `gtbuchanan/tooling`'s
`mise.toml`, which the Termux pin is kept in sync with).

## File Map

| File                                                                                                                                                        | Role                                                                                |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------- |
| [`home/.chezmoidata/mise.yaml`](../home/.chezmoidata/mise.yaml)                                                                                             | Pinned mise version for the Windows and Linux installs (Renovate-tracked)           |
| [`home/.chezmoidata/pkl.yaml`](../home/.chezmoidata/pkl.yaml)                                                                                               | Pinned `pkl` version for the Termux install (Renovate-tracked)                      |
| [`home/.chezmoiignore`](../home/.chezmoiignore)                                                                                                             | Gates the android scripts to Termux only                                            |
| [`home/.chezmoitemplates/dsc/user/pkl.yaml`](../home/.chezmoitemplates/dsc/user/pkl.yaml)                                                                   | Termux out-of-band `pkl` install, from the DSC user document                        |
| [`home/dot_local/bin/executable_pkl`](../home/dot_local/bin/executable_pkl)                                                                                 | Termux: launches that `pkl` through `grun`                                          |
| [`home/.chezmoiscripts/android/run_onchange_before_20-packages.sh.tmpl`](../home/.chezmoiscripts/android/run_onchange_before_20-packages.sh.tmpl)           | Termux mise and what the apply runs (`pkg`)                                         |
| [`home/.chezmoitemplates/dsc/user/packages.yaml`](../home/.chezmoitemplates/dsc/user/packages.yaml)                                                         | Termux native-bionic everyday tools and linters (`pkg`), from the DSC user document |
| [`home/.chezmoitemplates/install-mise.sh`](../home/.chezmoitemplates/install-mise.sh)                                                                       | Linux and macOS pinned mise install, through the release's `install.sh`             |
| [`home/.chezmoiscripts/windows/run_onchange_before_10-install-mise.ps1.tmpl`](../home/.chezmoiscripts/windows/run_onchange_before_10-install-mise.ps1.tmpl) | Windows pinned mise install, through the release's `install.ps1`                    |
| [`home/.chezmoitemplates/dsc/user/mise.yaml`](../home/.chezmoitemplates/dsc/user/mise.yaml)                                                                 | The DSC user document's shard that installs the global tools                        |
| [`home/dot_bashrc.tmpl`](../home/dot_bashrc.tmpl)                                                                                                           | `mise activate bash` (interactive)                                                  |
| [`home/dot_config/mise/conf.d/`](../home/dot_config/mise/conf.d)                                                                                            | Global mise config fragments, gated per-platform by their own ignore                |
| [`home/dot_config/mise/mise.lock`](../home/dot_config/mise/mise.lock)                                                                                       | Global tools' lockfile, with dependency graphs in `locks/` (`mise run lock:global`) |
| [`home/dot_config/powershell/profile.d/15-mise.ps1`](../home/dot_config/powershell/profile.d/15-mise.ps1)                                                   | `mise activate pwsh`                                                                |
| [`home/dot_profile.tmpl`](../home/dot_profile.tmpl)                                                                                                         | Shims dir on PATH (non-interactive)                                                 |

## mise Installation Per Platform

| Platform         | Source                         | mise binary    | Resolution path                      |
| ---------------- | ------------------------------ | -------------- | ------------------------------------ |
| Windows          | pinned release's `install.ps1` | `~/.local/bin` | shims at `%LOCALAPPDATA%\mise\shims` |
| Linux, macOS     | pinned release's `install.sh`  | `~/.local/bin` | `mise activate` / shims              |
| Android (Termux) | `pkg install mise`             | Termux prefix  | `mise activate` / shims              |

On Windows the user [DSC document](dsc.md) also puts
`%LOCALAPPDATA%\mise\shims` on the **user** PATH, so mise-managed tools
resolve even in non-interactive contexts that never run `mise activate`.

Windows, Linux and macOS pin mise itself. Termux takes `pkg`'s, a native
Android build, where upstream publishes only linux-musl. winget's `jdx.mise`
manifest sat six releases and eight days behind, long enough for a setting to
ship upstream and stay unreachable on the platform that wanted it, and
`mise.run` installed the latest build once and nothing upgraded it, so a host
kept the build it was set up with. So the version lives in
[`.chezmoidata/mise.yaml`](../home/.chezmoidata/mise.yaml) with a `renovate:`
annotation, and each platform's `run_onchange_before_10-install-mise` script
runs the installer that release publishes: `install.sh`, or `install.ps1` on
Windows. A release is immutable, so the pin fixes the installer, the archive it
fetches and the checksums it verifies. A version bump changes the rendered
script, so the next apply re-runs it.

`install.ps1` puts `mise-shim.exe` beside `mise.exe`: absent that, mise warns
and drops from the default `exe` shim mode to writing batch shims instead. The
macOS script uninstalls Homebrew's formula, so a host provisioned before the
switch drops its old copy rather than leaving two on PATH.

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

| Fragment                                                                                            | Active on       | Holds                                                                                |
| --------------------------------------------------------------------------------------------------- | --------------- | ------------------------------------------------------------------------------------ |
| [`cf.toml`](../home/dot_config/mise/conf.d/cf.toml)                                                 | all but Termux  | The `npm:cf` pin, Cloudflare's CLI, which needs node already on PATH                 |
| [`delta.toml`](../home/dot_config/mise/conf.d/delta.toml)                                           | every host      | The `delta` pin (Termux uses `pkg`)                                                  |
| [`disable-tools.toml.tmpl`](../home/dot_config/mise/conf.d/disable-tools.toml.tmpl)                 | every host      | Every host's `disable_tools`, Termux's workarounds included                          |
| [`dsc.toml`](../home/dot_config/mise/conf.d/dsc.toml)                                               | every host      | The `github:PowerShell/DSC` pin, the DSC v3 engine                                   |
| [`dscar.toml`](../home/dot_config/mise/conf.d/dscar.toml)                                           | every host      | The pins of the DSC resources dscar releases ([docs/dsc.md](dsc.md#dscar-resources)) |
| [`dua.toml`](../home/dot_config/mise/conf.d/dua.toml)                                               | every host      | The `dua` pin                                                                        |
| [`fzf.toml`](../home/dot_config/mise/conf.d/fzf.toml)                                               | every host      | The `fzf` pin                                                                        |
| [`gh.toml`](../home/dot_config/mise/conf.d/gh.toml)                                                 | every host      | The `gh` pin (proxied on Termux), and mise's GitHub token                            |
| [`gt.toml`](../home/dot_config/mise/conf.d/gt.toml)                                                 | personal hosts  | The `gt` pin (proxied on Termux)                                                     |
| [`home-assistant.toml`](../home/dot_config/mise/conf.d/home-assistant.toml)                         | personal hosts  | The `pipx:homeassistant-cli` pin                                                     |
| [`jq.toml`](../home/dot_config/mise/conf.d/jq.toml)                                                 | every host      | The `jq` pin (Termux uses `pkg`)                                                     |
| [`loki.toml`](../home/dot_config/mise/conf.d/loki.toml)                                             | personal Termux | The `loki-logcli` pin                                                                |
| [`m365.toml`](../home/dot_config/mise/conf.d/m365.toml)                                             | ewn Windows     | The `npm:@pnp/cli-microsoft365` pin, with keytar's build approved                    |
| [`node.toml`](../home/dot_config/mise/conf.d/node.toml)                                             | all but Termux  | node, which the pnpm globals run on                                                  |
| [`prometheus.toml`](../home/dot_config/mise/conf.d/prometheus.toml)                                 | personal Termux | The `promtool` pin                                                                   |
| [`release-age.toml`](../home/dot_config/mise/conf.d/release-age.toml)                               | every host      | The `minimum_release_age` quarantine                                                 |
| [`ripgrep.toml`](../home/dot_config/mise/conf.d/ripgrep.toml)                                       | every host      | The `ripgrep` pin                                                                    |
| [`skills.toml`](../home/dot_config/mise/conf.d/skills.toml)                                         | every host      | `skills.auto_sync` into `~/.agents/skills`: the `mise` skill and those tools ship    |
| [`starship.toml`](../home/dot_config/mise/conf.d/starship.toml)                                     | every host      | The `starship` pin                                                                   |
| [`termux.toml`](../home/dot_config/mise/conf.d/termux.toml)                                         | android         | `os = "linux"`, `libc = "musl"`, and PowerShell's globalization env                  |
| [`termux-dscar.toml.tmpl`](../home/dot_config/mise/conf.d/termux-dscar.toml.tmpl)                   | android         | `dscar.toml`'s entries again, each pointed at its Android archive                    |
| [`termux-home-assistant.toml.tmpl`](../home/dot_config/mise/conf.d/termux-home-assistant.toml.tmpl) | android         | The `pipx:homeassistant-cli` entry again, constrained to its locked versions         |
| [`uv.toml`](../home/dot_config/mise/conf.d/uv.toml)                                                 | every host      | uv, the engine mise's `pipx:` backend installs via                                   |
| [`worktrunk.toml`](../home/dot_config/mise/conf.d/worktrunk.toml)                                   | every host      | The `worktrunk` pin                                                                  |
| [`wrappers.toml`](../home/dot_config/mise/conf.d/wrappers.toml)                                     | every host      | `~/.local/bin/wrappers` ahead of the tool paths                                      |

**Dev toolchains stay out of the global namespace** on every platform. mise's
`core`/`aqua` backends install them cleanly, so each project's `mise.toml`
drives those versions. The exceptions are the runtimes other pins run on: uv
for the `pipx:` pins, and node for the pnpm globals. A project that pins its
own still gets it, since a project's `mise.toml` outranks the global config.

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
[`mise-disable-tools.toml`](../home/.chezmoitemplates/mise-disable-tools.toml),
which holds no versions for Renovate to read. Every host deploys every pin, so
one shared `mise.lock` matches all of them. Only `termux.toml`,
`termux-dscar.toml`, `termux-home-assistant.toml` and `sshd.toml`, which carry
settings, hooks and install options rather than pins of their own, are left
out by
[`conf.d/.chezmoiignore`](../home/dot_config/mise/conf.d/.chezmoiignore).

`disable_tools` also applies to project configs on the host, so it suits a
tool no project would pin. mise does not merge the key across fragments: a
second fragment setting it would replace the template's list, Termux's
entries with it.

`gt.toml` and `dscar.toml` hold the pins the manager can't resolve: gt
installs through the `forgejo` backend, and each dscar resource through an
alias. Each pin carries a `# renovate:` annotation instead, which a regex
manager in `renovate.json` reads. The Termux install, which can't use the
`forgejo` backend, reads its version from the same file with `fromToml`.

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

So the DSC user document's `mise` shard holds one
[`Dscar.Mise/GlobalTools`](https://github.com/dscar-rs/dscar/blob/main/crates/mise/docs/global-tools.md) instance, which
runs `mise install` from `$HOME` whenever a pin is missing. `$HOME` keeps the
global config the only thing in scope, since the same command inside a project
would install that project's toolchain too. A resource that runs a pinned tool,
such as the pnpm-globals shard's, depends on the instance, so `dsc` installs
the tool first on a new host. `dsc` is itself a pin, and the one the document
can't install, so each DSC runner installs it before applying.

It converges on every apply rather than firing on a change, because a tool can
go missing for reasons no pin records: an install directory pruned, a version
removed by hand, a machine restored from a backup that skipped it. Where
everything is present it costs a dry run.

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
dev dependencies. pnpm's built-in window is non-strict, so a catalog pin still
inside it installs anyway, and pnpm records an exact-version exclusion in that
install's own `pnpm-workspace.yaml` under its global directory. Every
global install replaces `globalPackagesConfig` whole
([`docs/pnpm-globals.md`](pnpm-globals.md)), which erases nothing only because
pnpm never writes the exclusion there. The out-of-band
installs rely on the `# renovate:` annotations in
[`.chezmoidata`](../home/.chezmoidata).

## Global Lockfile

[`mise.lock`](../home/dot_config/mise/mise.lock) records every global tool's
download and checksum for each platform, and
[`locks/`](../home/dot_config/mise/locks) the dependency graphs of the `npm:`
and `pipx:` tools. chezmoi deploys both beside `conf.d`, so every host installs
the graph reviewed here instead of resolving its own. Resolving at lock time
also applies `minimum_release_age` to transitive dependencies, which an exact
pin's install on a host does not.

`mise run lock:global` regenerates both after a pin changes. It points
`MISE_CONFIG_DIR` at the source directory, where mise skips the `.tmpl`
fragments, so `disable-tools.toml.tmpl` hides nothing and every tool is locked
for every platform.

A pin bumped without regenerating the lockfile makes each host re-resolve that
tool and rewrite `mise.lock`, which chezmoi reads as drift. The
`lock-global-mise` hk step relocks on commit when a fragment changes, and in CI
`mise run lock:global --check` fails on a pin the lockfile doesn't match.

Renovate relocks the pins it bumps by running `mise lock` in project mode.
mise 2026.12.11 and later keep the `locks/` directory the lockfile already
uses ([jdx/mise#16971](https://github.com/jdx/mise/pull/16971)), so that
relock matches what a host writes in global mode.

### Global Lockfile on Termux

Termux doesn't deploy the lockfile:
[`.chezmoiignore`](../home/dot_config/mise/.chezmoiignore) leaves out
`mise.lock` and `locks/` on android. mise installs a `pipx:` tool from its
graph with `uv sync --no-build`, and `homeassistant-cli` depends on native
packages such as `regex` and `zeroconf` that publish no Android wheels. The
pypi backend has no `allow_builds` option to build them from source, as the npm
backend does, so Termux resolves at install time and builds them with `clang`.

It resolves against the lock's versions, though, since a release the index
gains later may not build on Android.
[`termux-home-assistant.toml.tmpl`](../home/dot_config/mise/conf.d/termux-home-assistant.toml.tmpl)
copies the tool's entry from `home-assistant.toml`, which it overrides by
sorting later, and adds `uvx_args` naming a uv constraints file that
[a template](../home/dot_config/mise/constraints/pipx-homeassistant-cli.txt.tmpl)
writes from the locked graph. It also sets `install_env` CFLAGS that raise the
build target from Termux's API 24 to API 29, so a relock that takes a native
release calling a newer bionic function, as `regex` 2026.12.32 does with
`timespec_get`, still builds. Neither option can sit on `home-assistant.toml`'s
entry: mise locks no graph for a tool with `uvx_args` or `install_env`, and
`lock:global` skips `.tmpl` fragments, so the copy stays out of the lock.
A pypi option to build named sdists in a locked install
([jdx/mise#17882](https://github.com/jdx/mise/discussions/17882)) would let
Termux deploy the lock and retire both templates.

`mise run lock:global` still works on Termux for every pin except a new
`pipx:` version. mise stores a `pipx:` graph only after checking that the
host's Python installs it without building, so on Termux it warns and locks
that version without its graph. Lock that bump on another host, or leave it to
Renovate. A Linux container works too, but Termux's Docker runs in a VM that
can't see Termux's files, so a bind mount comes up empty: stream
`home/dot_config/mise` in and the result out with `tar` instead.

## Global mise Config Termux Fragment

Termux's mise detects `android/arm64`, which few tools publish builds for, and
`mise install` fails on any pin without one. The fragment sets `os = "linux"`
so mise uses linux-arm64 builds instead. Those run on bionic only when static,
and even then Android's seccomp filter kills some, and Go and musl network
clients find no DNS config (nor, for Go, CA certs) under `/etc`.

It also sets `libc = "musl"`: mise detects glibc on Termux and would otherwise
pick gnu builds, which can't load on bionic. musl builds lock under
`linux-arm64-musl`, so a project lockfile needs that platform
(`mise lock --platform linux-arm64-musl`) or each Termux install adds it. New
lockfiles include it, and later `mise lock` runs keep it.

The android entries in
[`mise-disable-tools.toml`](../home/.chezmoitemplates/mise-disable-tools.toml)
turn off tools whose linux build fails here or that Termux packages anyway.
Most then come from PATH, as `pkg` builds or release fetches (below).
`powershell` comes from the DSC user document instead, as a build Termux can
run. Each entry carries its own rationale; update it there
when a tool's Android story changes.

## Termux Proxy for Static Network Clients

Static linux builds can't resolve names on Android, and Go builds can't find
a CA bundle either. Rather than disabling such a tool, Termux can run it
through [`termux-proxy-exec`](../home/dot_local/lib/executable_termux-proxy-exec):
link the tool's name to it from `~/.local/bin/wrappers`, and it runs the mise
binary with `HTTPS_PROXY` pointed at a local privoxy and `SSL_CERT_FILE` at
Termux's bundle. privoxy resolves names through bionic. Its
[config](../home/dot_config/privoxy/config) makes it a plain forwarding proxy,
and [`run_after_90-services.sh`](../home/.chezmoiscripts/android/run_after_90-services.sh)
keeps its termux-services service enabled. A linked tool fails while privoxy
is down, and the processes it starts inherit the proxy, as hk's steps do. uv can't be proxied this way, because
mise's pipx backend bypasses the link; its `disable_tools` entry in
[`mise-disable-tools.toml`](../home/.chezmoitemplates/mise-disable-tools.toml)
explains.

## hk Pre-Commit Toolchain on Termux

Downstream repos run hk for pre-commit linting; on normal platforms mise
installs hk and the linters it drives from their own backends. On Termux the
linux assets those backends pick don't all run (see above), so the toolchain
is reconstructed from two install
routes, both landing wrappers/symlinks in `~/.local/bin`:

- **Native bionic builds from `pkg`** — tools Termux already packages are
  installed by
  [`run_onchange_before_20-packages.sh`](../home/.chezmoiscripts/android/run_onchange_before_20-packages.sh.tmpl)
  when the apply runs them, by the DSC user document's
  [`packages` shard](../home/.chezmoitemplates/dsc/user/packages.yaml)
  otherwise, and resolved from PATH (they're in `disable_tools`).
- **A patched release download** — pkl has no Termux package and can't be
  exec'd directly on bionic, so
  [`dsc/user/pkl.yaml`](../home/.chezmoitemplates/dsc/user/pkl.yaml) in the
  Termux [DSC user document](dsc.md#termux-runner) installs it and has
  `grun -c` patch its ELF interpreter, and a wrapper launches it through
  `grun` (provided by the `claude-code-termux` package; see
  [`claude-code.md`](claude-code.md)). hk evaluates Pkl in-process and never
  invokes pkl; pkl is installed for `gtbuchanan/tooling`, which calls it
  directly to author the hk-config package.

hk itself comes from mise, at each repo's own pin, as it does everywhere
else. Its musl build runs on bionic, but its Pkl evaluator fetches each
`package://` import over the network, so `~/.local/bin/wrappers/hk` runs it
through the [proxy](#termux-proxy-for-static-network-clients). The git hooks
reach that link too, because `mise x` puts the wrappers directory ahead of
mise's hk. Termux's own `hk` package can't stand in: hk must match the version
a repo's `hk.pkl` amends, and the package follows Termux's cadence.

The full per-tool breakdown (which backend fails and why each tool takes the
route it does) lives beside each android entry in
[`mise-disable-tools.toml`](../home/.chezmoitemplates/mise-disable-tools.toml).

## hk Toolchain Version Pinning

pkl is the one out-of-band Termux install left:
[`pkl.yaml`](../home/.chezmoidata/pkl.yaml) holds `pkl_version`, carrying a
`renovate:` annotation (datasource `github-releases`), rendered into the
Termux DSC document, which installs a bumped tag on the next apply. Keep it in
sync with `gtbuchanan/tooling`'s `mise.toml` so local Termux runs match what CI
installs through mise.

hk and arbitre, which hk runs as a workflow-lint step, need no pin here:
mise installs them on Termux from each repo's own pin, as it does everywhere
else.

## mise Skill

mise links its own `mise` skill, which describes the mise installed, into
`~/.agents/skills/`, along with the skills a tool ships for its active
version, such as worktrunk's. [`conf.d/skills.toml`](../home/dot_config/mise/conf.d/skills.toml)
turns on `skills.auto_sync`, so every `mise install` relinks them, the DSC
user document's `miseInstall` included. See [`agent-config.md`](agent-config.md)
for the skill deploy path shared by every tool.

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

| Gap                                                                                                                                                            | Dependency here                                                                                                                                                                                         |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Hooks and the `bootstrap` task run on every invocation and must be idempotent. Nothing re-runs a command when the content it depends on changes.               | The `run_onchange_*` scripts under [`.chezmoiscripts/`](../home/.chezmoiscripts), which each would need a stamp file of its own.                                                                        |
| No archive or single-file externals; a `[bootstrap.repos]` entry clones git and nothing else.                                                                  | The `type: archive` and `type: file` externals (agent skills, vim-plug, PowerShellEditorServices).                                                                                                      |
| Tera has no include across files. `read_file()` inserts another file without rendering it.                                                                     | [`.chezmoitemplates/`](../home/.chezmoitemplates), whose partials render into several outputs each.                                                                                                     |
| Windows configuration stops at packages. Bootstrap settings plugins (experimental since 2026.11.8) give OS settings a home, but only macOS ships one built in. | The [DSC documents](dsc.md), and [`winget.yaml.tmpl`](../home/winget.yaml.tmpl) beyond its `WinGetPackage` resources: VS Code extensions, PowerShell modules, scripts, and the scheduled-task resource. |
| No Termux `pkg` package manager in `[bootstrap.packages]`.                                                                                                     | [`run_onchange_before_20-packages.sh.tmpl`](../home/.chezmoiscripts/android/run_onchange_before_20-packages.sh.tmpl) and the `disable_tools` replacements it installs.                                  |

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
