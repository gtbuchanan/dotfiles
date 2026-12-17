# Home Assistant CLI

[`hass-cli`](https://github.com/home-assistant-ecosystem/home-assistant-cli)
drives a Home Assistant instance from the terminal. It is deployed on **personal
hosts only**, on every platform this repo supports. Credentials are wired up on **Windows and Termux**, by the same mechanism with platform-specific parts — see [Credentials](#credentials).

## File Map

| File                                                                                                                      | Role                                                                   |
| ------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------- |
| [`crates/hass-cli/`](../crates/hass-cli/README.md)                                                                        | Scopes credentials to hass-cli's process; `install:binaries` builds it |
| [`crates/vault/`](../crates/vault/README.md)                                                                              | Vault resolver + sealed cache; `vault hass` diagnoses it               |
| [`home/.chezmoiremove`](../home/.chezmoiremove)                                                                           | Deletes the retired `[env]` fragment from hosts that already had it    |
| [`home/.chezmoiscripts/android/run_onchange_before.sh.tmpl`](../home/.chezmoiscripts/android/run_onchange_before.sh.tmpl) | Installs Termux's native `uv`, the install engine on Android           |
| [`home/dot_config/mise/conf.d/home-assistant.toml`](../home/dot_config/mise/conf.d/home-assistant.toml)                   | The version pin, personal hosts                                        |
| [`home/dot_config/mise/conf.d/uv.toml`](../home/dot_config/mise/conf.d/uv.toml)                                           | uv, the engine mise's `pipx:` backend installs through                 |
| [`home/dot_config/mise/conf.d/wrappers.toml`](../home/dot_config/mise/conf.d/wrappers.toml)                               | Puts `wrappers/` ahead of mise's install directories                   |
| [`home/dot_local/bin/executable_hass-cli-postinstall`](../home/dot_local/bin/executable_hass-cli-postinstall)             | Event-loop shim for Python 3.14 venvs, run by the pin's postinstall    |
| [`home/dot_local/bin/hass-cli-postinstall.cmd`](../home/dot_local/bin/hass-cli-postinstall.cmd)                           | Windows no-op, so the shared pin's postinstall resolves there          |
| [`home/dot_local/bin/hass-vault.cmd`](../home/dot_local/bin/hass-vault.cmd)                                               | Shim, so the wrapper can name `hass-vault` as a bare command           |
| [`home/dot_local/bin/hass-vault.ps1`](../home/dot_local/bin/hass-vault.ps1)                                               | Vault resolver + DPAPI-wrapped cache, Windows                          |
| [`home/dot_profile.tmpl`](../home/dot_profile.tmpl)                                                                       | Puts `wrappers/` ahead of the mise shims                               |
| [`home/winget.yaml.tmpl`](../home/winget.yaml.tmpl)                                                                       | Puts `wrappers/` ahead of the mise shims on the user PATH              |
| [`test/HassVault.Tests.ps1`](../test/HassVault.Tests.ps1)                                                                 | Pester suite, Windows (`mise run test:pester`), in CI                  |

## Installation

The CLI is a Python application, pinned in mise's global namespace rather than
installed per-platform — see
[`mise.md`](mise.md#global-mise-config-fragments) for why a user-facing
application is the one thing allowed there, and how the fragment stays
Renovate-parseable.

mise's `pipx:` backend prefers `uv tool install` over pipx, so `uv` is pinned
alongside it. That covers Windows, Linux, and macOS, where mise installs uv
itself. On Termux it can't: the linux asset aqua picks needs glibc, so the
mise-managed uv is in Termux's `disable_tools` entries and Termux's own `pkg` build serves from
PATH instead. Termux packages a Python new enough for the CLI's floor, so the
same `pipx:` pin resolves there.

### Python 3.14 and the Event-Loop Shim

Termux's Python is past the CLI's ceiling, not just its floor. hass-cli 1.0.0 still calls `asyncio.get_event_loop()` from a thread with no running loop, which Python deprecated in 3.10 and removed in 3.14, so on Termux the affected subcommands died before reaching the network:

```text
error: RuntimeError: There is no current event loop in thread 'MainThread'.
```

`entity list` and `area list` take that path; `raw`, `state`, and `service` do not. It is unrelated to credentials — the failing commands are authenticated, they just never get that far.

The pin therefore carries a `postinstall` that runs [`hass-cli-postinstall`](../home/dot_local/bin/executable_hass-cli-postinstall), which drops a `sitecustomize.py` into the tool venv — Python imports that at startup, ahead of any application code, and establishing a loop there restores what the interpreter used to do implicitly.

Three things shaped that:

- **A setting would have been lighter.** The usual fix for a misbehaving `pipx:` tool is an environment variable steering uv — `UV_PRERELEASE` to let a pre-release dependency resolve, `UV_PYTHON` to pin an interpreter. `UV_PYTHON` is the analogue and is unavailable: Termux packages only 3.14 and uv cannot supply another, since python-build-standalone is glibc-linked and bionic won't run it.
- **`postinstall`, not a chezmoi script**, because the shim goes in a directory mise owns and discards on any reinstall or version bump. A `run_after_` script would only fire on the next `chezmoi apply`.
- **The install path comes from the environment.** mise sets `MISE_TOOL_INSTALL_PATH`, with `MISE_TOOL_NAME` and `MISE_TOOL_VERSION`. Templating the command does not survive: there is no install-path variable, and `{{version}}` reaches the script as the literal `{version}`.

The script gates on the venv's interpreter rather than the OS, so a Linux or macOS host whose uv lands on 3.14 is repaired too, and one on an older interpreter has any stale shim removed. Windows gets a deliberate no-op `.cmd`, because the pin is plain TOML shared by every personal host and a command that did not resolve there would fail `mise install`.

## Credentials

hass-cli takes its server and token from `HASS_SERVER` / `HASS_TOKEN` (or from flags) on **every** invocation, so something has to put them in the environment; the [`hass-cli` README](../crates/hass-cli/README.md) says why. Both platforms now answer that the same way — a wrapper on PATH — and what remains different is what each platform can seal a cache with.

|               | Windows                    | Termux                             |
| ------------- | -------------------------- | ---------------------------------- |
| Delivery      | `hass-cli` wrapper on PATH | `hass-cli` wrapper on PATH         |
| Token reaches | hass-cli's process         | hass-cli's process                 |
| At rest       | DPAPI                      | Android hardware keystore          |
| On a miss     | resolves, fails loudly     | resolves, may prompt, fails loudly |

Windows arrived there second. It shipped on mise `[env]`, which put the token in every process mise spawned through a shim and in every child of an activated shell, and left it readable via `mise env` — all three measured, and all three now closed. `[env]` is gone from every platform, and the fragment that carried it is listed in [`.chezmoiremove`](../home/.chezmoiremove), since dropping a file from the source only stops chezmoi managing it: a host that already had it would have gone on exporting the token.

### Why Not a Shell Wrapper

A shell _function_ named `hass-cli` only exists in shells that loaded a profile. Agent harnesses, scripts, and any non-interactive shell resolve the mise shim on PATH instead, get no credentials, and fall through to zeroconf discovery — `Found no Home Assistant on local network. Using defaults`. That is the common case, not an edge case: it is how every agent-driven invocation behaves. It is why `[env]` was the first answer on Windows, and why the replacement had to be an executable rather than a function.

Two smaller traps ruled out alongside it:

- Dispatching through `mise exec -- hass-cli` looks tidier and is worse. In an activated shell `mise` is itself a function, and forwarding through it drops the standalone `--`, so mise's parser claims the first hass-cli flag that collides with one of its own (`error: unexpected argument '--timeout' found`). It fails only on colliding arguments, so it looks fine until it doesn't.
- Passing `--server` / `--token` as flags would put a long-lived token in the command line, readable from any process listing.

### The Termux Wrapper

A wrapper _executable_ is a different thing from a shell function, and it does work — every caller reaches a file on PATH. The obstacle is that mise puts its shims directory ahead of `~/.local/bin`, so a wrapper there is shadowed by the tool's own shim.

The fix is ordering, and both mutations belong to this repo:
[`dot_profile`](../home/dot_profile.tmpl) prepends `~/.local/bin/wrappers` ahead of the shims, for shells that never activate mise, and
[`conf.d/wrappers.toml`](../home/dot_config/mise/conf.d/wrappers.toml) puts it ahead of mise's install directories for shells that do — from mise's own config, because a profile prepend is undone by the next `hook-env` run. Checked in pwsh, `cmd`, and Git Bash, in a fresh shell and after repeated `hook-env` runs.

It gets its own directory rather than putting `~/.local/bin` in front, which would change resolution for everything in there to win one name. Nothing in `~/.local/bin` collides with a shim today — but only because the tools that would (`pnpm`, `node`) are the ones Termux's `disable_tools` entries disable, so mise generates no shim for them. Should one leave that list later, it would start shadowing mise's copy by way of a PATH change made years earlier for hass-cli. A dedicated directory keeps the reordering scoped to what asked for it, and says so.

**What this buys, beyond scoping the token:** the wrapper runs only because someone ran hass-cli. That dissolves the constraint behind most of the Windows design — mise cannot tell hass-cli from anything else it runs, but the wrapper does not have to. The [`hass-cli` README](../crates/hass-cli/README.md#credential-handoff-and-failure-behavior) covers what that allows on Termux: it may prompt on a miss and it fails loudly.

`disable_tools` would also drop the shim and free the name, and is not needed: the wrapper simply wins. It would additionally stop mise installing the tool, which is the pin's whole purpose.

### The Windows Wrapper

The same binary, built for Windows. `install:binaries` puts `hass-cli.exe` in `wrappers/` on personal hosts, and every shell finds it under the bare name: cmd and PowerShell through `PATHEXT`, Git Bash because MSYS tries a name with `.exe` appended. It resolves the pair through the vault crate in its own process, as on Termux, from a cache sealed under a DPAPI-protected key; the [vault README](../crates/vault/README.md#sealing-the-cache-on-windows) covers that store.

Windows has no `exec`, so the wrapper stays as a parent holding the same values until hass-cli exits, then exits with its code. That is untidy rather than weaker, since reading them there needs the access that reading the child's environment already needs. Ctrl+C reaches every process on the console, so the wrapper claims it and keeps waiting while hass-cli handles it; left to the default, it would die at once and hand the prompt back with hass-cli still writing.

**It runs the installed binary, never mise's shim.** The shim dispatches through `mise x`, which finds `hass-cli` by name on a PATH that [`conf.d/wrappers.toml`](../home/dot_config/mise/conf.d/wrappers.toml) leads with `wrappers/`, so it lands on the wrapper again and the two start each other without end. The wrapper asks `mise which hass-cli` for the install's path instead.

**No shell parses the arguments a second time.** The wrapper starts that `.exe` directly, quoting each argument for the C runtime parser hass-cli.exe uses. The scripts it replaced each fought a second parse. A `.cmd` runs `"%SHIM%" %*`, which cmd parses again after expanding it, and cmd does not treat `\"` as an escape: each one toggles its quote state, and a `|`, `&`, `<` or `>` left outside a quoted span becomes an operator. `--json '{"template": "{{ 2.6 | round }}"}'` ran `round` as a command. Working around that took a `.cmd` for cmd, a `.ps1` for PowerShell and an extensionless script for Git Bash, each resolving credentials its own way; one executable retires all three.

PATH ordering takes two mutations here as well, mirroring `.profile` and the mise fragment:
the user DSC document's `mise` shard puts `wrappers/` on the **user** PATH ahead of the mise shims, for callers that never activate mise, and
[`conf.d/wrappers.toml`](../home/dot_config/mise/conf.d/wrappers.toml) puts it ahead of mise's _real_ tool directories for everything else. The shard's wrappers entry names the shims as the entry it must precede, so position is what it enforces, since a wrapper below the shim it shadows is the same as no wrapper at all.

### The Cost

hass-cli's own startup dominates any invocation, which is what makes the sealed cache affordable without a faster tier above it. Measured on-device:

|                                 | per `hass-cli` call |
| ------------------------------- | ------------------: |
| hass-cli's own startup (floor)  |              876 ms |
| wrapper + keystore-sealed cache |            ~1610 ms |

The keystore round trip is a `termux-api` IPC call costing the better part of a second. One per invocation is affordable against that floor plus a network round trip; one per _mise command_ would not have been, which is the trap `[env]` fell into on both platforms.

Windows keeps its DPAPI-sealed cache for a different reason: a vault lookup there is dominated by `bw` starting Node, and sealing the pair turns a repeat call from seconds into milliseconds. `[env]` made that cache mandatory; the wrapper makes it merely worthwhile.

The resolver returns both values from one lookup for the same reason — splitting them across two would pay for the keystore twice.

### What `redact` Does Not Do

This is why `[env]` was abandoned rather than tuned. Entries were marked `redact = true`, which does less than the name suggests. **Measured on Termux:** the values stay out of `mise doctor`, but `mise env` prints both in full, and `mise env --redacted` narrows the listing to the redacted variables rather than masking their values — a shortcut to the secrets, not a mask.

**Windows was then measured too, and behaved the same** — `mise env` printed the token in full there despite `redact`. Worth having checked rather than assumed: mise's handling of an `[env]` exec's stderr genuinely does differ between the two platforms, so the two were not safe to infer from each other.

Neither platform puts the token in `[env]` anymore, so the exposure is closed on both. Re-measured on Windows after the switch: no `HASS_*` in `mise env`, none in a process spawned by `mise exec`, none in a child of an activated shell.

### Failure

A wrapper fails loudly on both platforms: the failure belongs to `hass-cli` alone, so it exits non-zero and says why. On Windows that surfaces the resolver's actual reason _and_ the wrapper's guidance, where the old `[env]` path printed nothing at all.

That silence was the reason `[env]` needed `|| exit 0`: without it a locked vault, a renamed item, or an offline `bw` failed **every** mise command on the host, so a failed lookup had to yield an empty value and let hass-cli fall through to zeroconf. Nothing needs that bargain now.

Whether mise shows an `[env]` exec's stderr **differed by platform**, which is worth recording since it is what made the two platforms unsafe to reason about interchangeably. On Windows it was swallowed, so a failed lookup really was silent and `hass-vault check` was the only way to see the reason. On Termux it was printed, once per variable — better, but it meant anything routine written there would repeat on every mise command, which is why the Termux resolver reserves stderr for genuine faults.

`vault hass check` and `vault hass status` diagnose the credentials without printing them, on both platforms; the [vault README](../crates/vault/README.md#usage) describes both.

### Vault Item

The resolver expects one vault item per instance: a login URI, a `CLI Token` custom field holding a [long-lived access token](https://www.home-assistant.io/docs/authentication/#your-account-profile), and a `CLI ID` custom field naming the instance (see [Multiple Home Assistant Instances](#multiple-home-assistant-instances)). The [vault README](../crates/vault/README.md#profiles-and-the-vault-items-they-search) covers how the search finds the item, the first-URI rule, the `bw sync`, and `HASS_VAULT_ITEM`. The item is found by search rather than by a fixed id, so it stays renameable and no vault identifier is committed here.

**The URI must be `https://`**, on both platforms. Home Assistant is commonly reached at `http://` on a LAN, which makes this a policy rather than a universal truth, but a loud failure beats silently shipping a long-lived token in the clear if the vault item is ever edited. Reach the instance through TLS — Nabu Casa, a reverse proxy, or a tunnel — rather than pointing the item at a bare LAN address.

### Multiple Home Assistant Instances

More than one Home Assistant instance can be reachable from one host — a second household's, say. `HASS_VAULT_INSTANCE` chooses between them, defaulting to `home`:

```sh
hass-cli entity list                             # home
HASS_VAULT_INSTANCE=parents hass-cli entity list
```

PowerShell has no per-command env syntax, and a stray `$env:HASS_VAULT_INSTANCE` points every later call at the wrong house. **`& { … }` does not help**, however much it looks like it should: it opens a new _scope_, but `$env:` writes to the **process** environment, which no scope contains. The value outlives the block.

Either clear it under `finally`, so an error mid-command cannot leave it set:

```powershell
$env:HASS_VAULT_INSTANCE = 'parents'
try { hass-cli entity list } finally { $env:HASS_VAULT_INSTANCE = $null }
```

or push it into a child process, where the scoping is real:

```powershell
pwsh -NoProfile -c '$env:HASS_VAULT_INSTANCE = "parents"; hass-cli entity list'
```

Git Bash and Termux have the per-command form and need neither.

The [vault README](../crates/vault/README.md#instances-of-one-service) covers how an instance is selected by its `CLI ID` field, which ids are valid, and how each instance gets its own cache. Naming an id that no item carries fails and lists the ids that do exist.

### Rotating the Token

Update the `CLI Token` field in the vault item, then run `vault hass refresh`, with `HASS_VAULT_INSTANCE` set if the rotated token was not the default instance's.

`refresh` removes every cache of the profile, so each instance costs one vault round trip afterward. That is deliberate: refreshing the instance you asked for must not leave another serving a pair sealed under a superseded generation. The [vault README](../crates/vault/README.md#refreshing-after-a-token-rotation) covers the epoch.

The second step is not optional. A resolve never reaches `bw` while a valid cache holds, so the cache keeps serving the previous token for the rest of its idle window until `refresh` drops it.

The failure this prevents does not look like a stale credential. The lookup still finds the item, so the resolver returns a well-formed token and reports success, and only Home Assistant rejects it:

```text
error: HTTPError: 401 Client Error: Unauthorized
```

`check` reports success in that state too, since it verifies that credentials resolve, not that they are accepted. **A 401 shortly after a rotation means the cache is behind, not that anything is broken.**

### The Sealed Cache

A vault lookup costs seconds and may prompt, so the resolver caches the pair. The vault crate seals it on both platforms, under a key derived inside the Android hardware keystore on Termux and a DPAPI-protected one on Windows; the [vault README](../crates/vault/README.md#cache-layout-and-seal-binding) covers the construction and the keystore's missing-alias trap. On Termux the cache is inert on any other device, which DPAPI's binding to the user identity does not give.

**The seal binds the search term as well**, alongside the expiry, the instance and the epoch. A read consults the cache before it ever reaches the vault, so without it `HASS_VAULT_ITEM` pointed at a second item returns the _first_ item's credentials for the rest of the idle window. That failure is silent: the resolver reports success and hands over a perfectly valid credential for the wrong instance.

The idle window slides, but only once more than half spent — rewriting costs another round trip to the store, and an idle timeout need not be exact. It stays under the session cache's, so the credential cache cannot outlive the session cache beneath it. A lapse costs a vault lookup, not a silent failure.

`refresh` discards the cached pair and resolves again — on both platforms, and the answer to a rotated token.

`vault hass reset` also deletes the store's key: the hardware key on Termux, `kek.dpapi` on Windows.

## Other Platforms

Linux and macOS install the CLI but have no credential store, so they get no credentials. The vault crate needs a store backend for each (Keychain, libsecret) because the at-rest binding is a platform API; #420 and #421 track them. The Rust wrapper and its PATH ordering would carry over unchanged — `.profile` and `.bashrc` already carry the mutations.

## Git Bash Path Arguments

Credentials resolve the same in Git Bash as in PowerShell. What differs is
argument handling: MSYS2 rewrites arguments that look like Unix paths into Windows
paths, so

```sh
hass-cli raw get /api/
```

sends `C:/Program Files/Git/api/` and fails with a URL like
`https://home-assistant.example.comC:/Program Files/Git/api/`. The credentials
were fine; the path was mangled before hass-cli saw it. Suppress the conversion
for commands that take URL paths:

```sh
MSYS2_ARG_CONV_EXCL='*' hass-cli raw get /api/
```

Subcommands that take no path-shaped argument (`entity list`, `state get`, …)
are unaffected, as is PowerShell.
