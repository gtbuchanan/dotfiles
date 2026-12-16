# DSC v3

Machine configuration outside `$HOME` is moving from `winget configure` to
[DSC v3](https://learn.microsoft.com/powershell/dsc/overview) documents that
`dsc config set` applies directly. winget's own DSC processor spawns a `dsc`
process per resource, and each one repeats resource discovery, so the same
resources converge in seconds when `dsc` runs the document itself.

## File Map

| File                                                                                                                                                | Role                                                                                       |
| --------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| [`home/.chezmoitemplates/dsc/admin.yaml`](../home/.chezmoitemplates/dsc/admin.yaml)                                                                 | The admin document: resources that need elevation, assembled from its shards               |
| [`home/.chezmoitemplates/dsc/admin/`](../home/.chezmoitemplates/dsc/admin)                                                                          | One shard per concern, such as `sshd.yaml`                                                 |
| [`home/.chezmoitemplates/dsc/user.yaml`](../home/.chezmoitemplates/dsc/user.yaml)                                                                   | The user document: resources the user applies to their own account                         |
| [`home/.chezmoitemplates/dsc/user/`](../home/.chezmoitemplates/dsc/user)                                                                            | Its shards, one per concern                                                                |
| [`home/.chezmoiscripts/windows/run_onchange_after_zz-dsc-admin.ps1.tmpl`](../home/.chezmoiscripts/windows/run_onchange_after_zz-dsc-admin.ps1.tmpl) | Windows admin runner: the admin document through sudo                                      |
| [`home/.chezmoiscripts/windows/run_onchange_after_zz-dsc-user.ps1.tmpl`](../home/.chezmoiscripts/windows/run_onchange_after_zz-dsc-user.ps1.tmpl)   | Windows user runner: the user document, unelevated                                         |
| [`home/.chezmoiscripts/darwin/run_onchange_after_zz-dsc-admin.sh.tmpl`](../home/.chezmoiscripts/darwin/run_onchange_after_zz-dsc-admin.sh.tmpl)     | macOS admin runner: the same, with one password prompt                                     |
| [`home/.chezmoiscripts/darwin/run_onchange_after_zz-dsc-user.sh.tmpl`](../home/.chezmoiscripts/darwin/run_onchange_after_zz-dsc-user.sh.tmpl)       | macOS user runner                                                                          |
| [`home/dot_config/mise/conf.d/dsc.toml`](../home/dot_config/mise/conf.d/dsc.toml)                                                                   | The `dsc` pin, and why it is a preview                                                     |
| [`crates/dsc-apply/`](../crates/dsc-apply)                                                                                                          | Applies each document, and does everything an apply needs elevated                         |
| [`crates/dsc-resource/`](../crates/dsc-resource)                                                                                                    | The [command-line contract](../crates/dsc-resource/README.md) the repo's resources share   |
| [`crates/dsc-path-entry/`](../crates/dsc-path-entry)                                                                                                | `Dotfiles.Windows/PathEntry`: one PATH entry, present and optionally ahead of another      |
| [`crates/dsc-github-release-asset/`](../crates/dsc-github-release-asset)                                                                            | The [`Dotfiles/GitHubReleaseAsset`](../crates/dsc-github-release-asset/README.md) resource |

## Documents by Privilege

Documents split by the privilege their resources need, not by OS. The admin
document holds what only an elevated process can apply, such as files under
`%ProgramData%`. The user document holds what the user applies to their own
account, such as user-scope environment variables, and the runners apply it
after the admin document, since what it configures can depend on what the
admin document installs. A shard every OS shares picks its paths per OS.

Each concern is a shard under `dsc/admin/` or `dsc/user/`, a fragment of
its document's `resources` list. Each document lists the shards each OS
takes, and renders an empty list for an OS that takes none. The shards are
joined before `dsc` sees them, so each document is still one `dsc` process
and one resource discovery, with `dependsOn` reaching across its shards, and
the admin document raises one elevation prompt. DSC's own
`Microsoft.DSC/Include` would run a nested `dsc` per included file, repeating
discovery for each.

`directives.securityContext: elevated` makes `dsc` refuse the admin document
from a process that is not elevated, before any resource runs, rather than
failing partway through. The user document's `restricted` refuses the reverse,
an elevated run, which on macOS and Linux would write into root's home.

## Windows Runner

Each document has its own runner, `run_onchange_after_zz-dsc-admin.ps1.tmpl`
and `run_onchange_after_zz-dsc-user.ps1.tmpl`, which renders it into itself,
so `run_onchange_` re-runs a runner only when its own document changes. A
change to the user document alone raises no UAC prompt. The `zz-` prefix
orders both after `run_after_mise-install`, which installs `dsc` on a fresh
host, and chezmoi's alphabetical order runs the admin runner first.

`dsc` cannot elevate itself, so the admin runner hands its document to `dsc-apply`
through `sudo`, which runs it in one elevated process. Inline sudo raises a
UAC prompt on every call and caches nothing, so anything else an apply needs
elevated, such as restarting a service a resource reconfigured, belongs in
`dsc-apply` rather than in a second `sudo`. It is a Rust crate rather than a
script so every OS's runner can share it, and `install:binaries` builds it
like the others.

Inline sudo is what `bootstrap.ps1` turns on before the first apply; the
runner stops with instructions on a host where it is off. It passes the real
`dsc.exe` from `mise which` rather than mise's shim, because `dsc` finds its
resources in its own directory and the elevated process has no other route to
it.

Finding a resource is not running it: a manifest names its executable bare,
such as `registry`, and `dsc` resolves that through PATH. The elevated PATH
holds mise's shims rather than `dsc`'s directory, so `registry` resolves to a
shim, and a JSON-RPC resource started through one misses the 250ms `dsc`
allows for its handshake. `dsc-apply` puts `dsc`'s directory first on the PATH
it hands `dsc`.

The user runner hands its document to `dsc-apply` directly, without `sudo`.

Each run prints the resources that changed and the properties that moved.
Nothing printed means the host was already in the documents' state.

## macOS Runner

The macOS runners work as the Windows ones do: each renders its document into
itself, and both run after `run_after_mise-install`. The admin runner makes one
elevated call to `dsc-apply`, passing the real `dsc` from `mise which` because
the elevated process searches a reset `PATH`, and the user runner applies its
document without elevation. On a terminal that elevated call is `sudo`, which
asks for the password there.

An apply run by an agent has no terminal for sudo to read from, so there the
runner raises macOS's authorization dialog instead, through `osascript`'s
`do shell script ... with administrator privileges`. The dialog names the
command it is about to run. Two differences from sudo would otherwise break
it: `do shell script` hands root the caller's whole environment, which
`env -i` resets, and it drains the command's stderr only at exit, so dsc
blocks once its trace fills the pipe unless stderr goes to stdout.

It passes no `--restart`. launchd starts a fresh sshd for each connection, so
a login reads the configuration as it stands, and nothing on macOS so far
reads its configuration only at start.

## Repo Resources

Where DSC ships no resource that fits, the repo builds its own as a crate,
installed by `install:binaries` beside `dsc-apply` with its
`*.dsc.resource.json` manifest. `dsc-apply` puts its own directory on the
PATH it hands `dsc`, right after `dsc`'s, so these resources are found even on
a host whose PATH doesn't hold `~/.local/bin` yet, which is one of the things
they set.

`Dotfiles.Windows/PathEntry` owns one entry of a user or machine PATH-like
variable. It asks only that the entry be present and, given `before`, that it
precede that other entry when both are present, so each concern can own its
own entry without contending with the others for a position.
`Microsoft.Windows/EnvironmentPathVariable` places entries first or last
instead, and two instances on one variable move each other on every run. The
resource leaves every other entry alone, compares entries after Windows
expands their `%NAME%`, and writes its own as given, keeping the variable's
registry type. It reports `inOrder` beside `_exist`, so a set that only moves
the entry still shows as a change.

`Dotfiles/GitHubReleaseAsset` keeps a GitHub release asset's archive
extracted into a directory and current with its tag, updating a program even
while it runs; see the
[`dsc-github-release-asset` README](../crates/dsc-github-release-asset/README.md).
