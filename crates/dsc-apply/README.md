# dsc-apply

Applies a [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) document with `dsc config set`, reports what changed, and restarts the services that the change reconfigured, all in one process. Each OS's DSC runner calls it, the admin runner through `sudo`. `dsc` cannot elevate itself, and inline `sudo` raises a UAC prompt on every call and caches nothing, so anything else an apply needs elevated belongs here rather than in a second `sudo`. How the documents, runners and shards fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md).

## Usage

```text
dsc-apply --dsc <PATH> --document <PATH> [--restart <SERVICE=RESOURCE,...>]...
```

1. `--dsc` is the real `dsc` executable, not mise's shim. `dsc` finds its resources in its own directory, which an elevated process can't reach through the shims.
1. `--document` is the rendered configuration document.
1. `--restart` names a service that reads its configuration only at start and the document's resource names that configure it. Repeat it per service. The Windows admin runner passes `sshd=sshdConfig,sshdKeysOnly,sshdPowerShell`.

## What it reports

It runs `dsc --progress-format none config set --file <document>`. dsc's trace passes through on stderr, and its JSON results are read from stdout. For each resource that reported changed properties, it prints `dsc: <resource> changed <property>, <property>`. Nothing printed means the host was already in the document's state.

A restart follows only when a changed resource appears in a `--restart` spec and its service is running. It prints `dsc: restarting <service>`. A stopped service stays stopped, since it reads the new configuration on its next start, and a service that isn't installed counts as stopped. A failure, whether dsc failing, output that isn't dsc's results, or a service that can't be queried or restarted, prints `dsc-apply: <message>` on stderr and exits 1.

## PATH the child dsc receives

dsc runs a resource by the bare name in its manifest, resolved through PATH, and the elevated PATH holds mise's shims. A JSON-RPC resource started through a shim misses the 250ms `dsc` allows for its handshake. So `dsc-apply` hands `dsc` a PATH that begins with `dsc`'s own directory, then the directory holding `dsc-apply` itself. The second entry is where `install:binaries` puts the repo's own resources, such as dsc-path-entry, so they are found even on a host whose PATH doesn't hold `~/.local/bin` yet, which is one of the things they set.

Of the inherited PATH, only the first directory holding each of a short allow-list of executables follows: the shell (`cmd` on Windows, `sh` elsewhere), standing for the system directory; `sshd`, without which the OpenSSH resources' manifests don't register; and, outside Windows, the tools the repo's resources run by name: `curl` and `tar` for dsc-github-release-asset, which macOS keeps apart from `sh`, and Termux's `grun` for dsc-glibc-patch. Every other directory is dropped, because dsc scans each one for manifests on every run and registers a discovery extension only when its executable resolves there. With pwsh and Windows PowerShell on PATH, their extensions cost the Windows documents several seconds a run and find nothing they use. Each run warns that `Microsoft.Windows.Appx/Discover` found no `powershell`; that is the extension being skipped. A resource whose manifest needs another executable on PATH, or that runs one by name, needs it added to `REQUIRED` in `src/main.rs`.

## Service restarts by platform

Service management is implemented on Windows only, through the service control manager. A restart stops the service, polls up to 30 seconds for it to reach the stopped state, then starts it. On other OSes any query or restart returns an error saying so. The macOS runner passes no `--restart`, because launchd starts a fresh sshd for each connection and nothing on macOS reads its configuration only at start, so the error is not reached.

The runner side of elevation, including the `osascript` fallback on macOS when no terminal is available for `sudo`, lives in the runner scripts and is described in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#macos-runner).
