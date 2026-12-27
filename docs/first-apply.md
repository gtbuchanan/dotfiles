# First Apply Tests

A first `chezmoi apply` runs on a machine that has nothing yet: no `.profile`,
no mise, no shims, no Rust build. Every host in use already has them, so these
container tests are the only check of that run. Each one applies the committed
tree at `HEAD` in a new container, and `--again` applies a second time in the
container the last run left. `--hosttype ewn` applies for a work host rather
than the default `personal`, in an image and container of its own.

| Test                                | Image                                                                           | Task                                                                            |
| ----------------------------------- | ------------------------------------------------------------------------------- | ------------------------------------------------------------------------------- |
| `mise run test:first-apply debian`  | [`test/first-apply/debian/Dockerfile`](../test/first-apply/debian/Dockerfile)   | [`.config/mise/tasks/test/first-apply`](../.config/mise/tasks/test/first-apply) |
| `mise run test:first-apply android` | [`test/first-apply/android/Dockerfile`](../test/first-apply/android/Dockerfile) | [`.config/mise/tasks/test/first-apply`](../.config/mise/tasks/test/first-apply) |

## First Apply in CI

[`first-apply.yml`](../.github/workflows/first-apply.yml) runs both tests on
Ubuntu runners: Debian on x86_64, and android on arm64, since every device
the repo targets is arm64 and its Termux shards install aarch64 builds only.
It runs on every pull request and push to `main`, weekly for what changes
outside the repo between them, such as packages, releases and mirrors, and by
hand. It installs mise only to run the task: the apply in the container
installs its own tools.

## What the Image Holds

The image holds `HEAD` as `git archive` sends it, so commit what you want
tested. It answers the `hosttype` prompt with `--hosttype` and sets
`lintSkipExternals`, so no external is fetched: the dev repos clone over SSH,
and the container has no key. chezmoi is in `/usr/local/bin`, where a package
manager would put it, so the apply starts without `~/.local/bin` on PATH, as
a new host's does.

The Termux image is `termux/termux-docker` at the daemon's architecture, with
chezmoi and git from `pkg` and nothing else: the apply's own packages script
installs the rest. A container has no Android framework, so the commands that
need one get stubs in a directory ahead of `$PREFIX/bin`, each with its reason
in the Dockerfile.

## GitHub API Token in a Run

The apply's release lookups call GitHub's API, which allows an IP 60
unauthenticated requests an hour. The task passes `GITHUB_TOKEN` into the
container when it's set, and the workflow sets it from the job's token, since
CI runners share addresses. Locally, `GITHUB_TOKEN="$(gh auth token)" mise run
test:first-apply debian` does the same; without it, a host that has run out
fails the apply at its first release not yet installed.

## How Long a Run Takes

A run builds every crate from cold, 7 to 11 minutes for Debian and about 30
for Termux, which also installs its packages, and prints nothing for minutes
at a time while it builds. `docker top <container>
-eo pid,etime,args` shows whether it is still moving. `--again` keeps that
build. `docker commit` of the container to save it ran past five minutes on
the build tree, so rerun the container instead.

## What a Run Leaves Behind

A run keeps its container, build and all, for `--again`: several gigabytes.
Each rebuild prunes the images earlier builds left untagged, found by the
`dotfiles.first-apply` label. `--clean` removes the host type's container
and image once you're done testing.

## Running From Termux

`docker` on Termux reaches the daemon in the Android Terminal app's VM (see
[`avf.md`](avf.md)), which can't see Termux's files outside `~/code`. The
build context travels over the Docker API, so the tasks need no mount.
