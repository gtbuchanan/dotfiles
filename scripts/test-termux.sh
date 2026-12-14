#!/usr/bin/env bash
#
# Container-side half of the test:termux task: make a fresh termux/termux-docker
# enough like a device to run the checks, then hand off to mise. Runs INSIDE the
# container (or on a real Termux device, where all three steps below are already
# true and each is a no-op).
#
# It runs `mise run test:fast` -- the same aggregate every other leg runs -- so
# a leaf added there is picked up here with no second edit. Anything that named
# the leaves itself, or parsed them out of the task file, would be a second
# copy of the membership free to drift from the first.
#
# Where a container differs from a device, the difference is restored rather
# than worked around:
#
#   - mise is not installed. It is packaged by Termux, so the container gets the
#     real thing rather than a stand-in.
#   - $LD_PRELOAD is not set. termux-exec ships in the image but its postinst
#     cannot arm it, because that reads an Android build property `getprop`
#     does not answer in a container. Without it, `#!/usr/bin/env bash` finds no
#     interpreter -- Termux has no /usr/bin -- so mise fails to exec its own
#     task files. A device has this shim; setting it here means repo scripts can
#     keep the portable shebang every other platform needs.
#   - mise's config is not trusted. The bind mount is read-only and outside any
#     path mise trusts by default.
#   - The checkout is not writable. test:turbo needs node_modules, and turbo
#     and eslint write their caches into the tree, so a read-only mount gets a
#     writable copy. A device's checkout is writable, and it runs in place.
#
# --skip-tools because the checks want Termux's own binaries, not mise's: most
# of what mise.toml pins has no Android target at all (which is what
# conf.d/termux.toml documents for a device), and mise's npm backend panics
# outright here -- `Expect rustls-platform-verifier to be initialized`. A device
# never notices, having installed those once long ago; a container is always
# fresh. Nothing under test needs them.
#
# Nothing here runs git against the repository itself -- the read-only bind
# mount's .git may be an unmounted host path. git is installed for turbo, which
# hashes through the repository the copy below gets of its own, and for the
# statusline suite, which builds throwaway repositories under $TMPDIR to check
# the git segment, which renders on a device too.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)

# chezmoi renders the sources under test; jq and node back the shell suites'
# resolver. Those are disable_tools entries on a device, resolved from PATH.
# git is a plain Termux package that mise never manages, here for the
# statusline suite's throwaway repositories. cargo builds, lints and tests the
# crates under test:turbo; the `rust` package provides it, as on a device.
missing=
for tool in cargo chezmoi git jq mise node npm; do
  command -v "$tool" >/dev/null || missing="$missing $tool"
done
if [ -n "$missing" ]; then
  # With no mirror chosen, pkg picks at random from every mirror Termux lists,
  # and CI kept drawing ones that timed out, rate limited, or answered 404.
  # The default mirror, a Cloudflare cache of the official repository, avoids
  # those. A device that already has a mirror chosen keeps it.
  chosen=$PREFIX/etc/termux/chosen_mirrors
  if [ ! -e "$chosen" ] && [ ! -L "$chosen" ]; then
    ln -s "$PREFIX/etc/termux/mirrors/default" "$chosen"
  fi

  # Any mirror can still be caught mid-update: the cache has served a
  # Packages file that no longer matched the index it was listed in. That
  # clears once the cache catches up, so the update and install are retried
  # together; retrying only the install would reuse the stale index.
  #
  # `node` is the binary; `nodejs` is the package that provides it. npm is
  # only a recommendation of nodejs, so it is named here. `cargo` comes from
  # `rust`, whose standard library is named too: rust depends on it at any
  # version, so a stale one would survive the install (see the bootstrap's
  # run_onchange_before.sh.tmpl).
  #
  # Without recommends because git recommends openssh, which nothing here
  # needs, and a package pulled in that way can fail the whole install: the
  # index once listed an openssh build that two mirrors in a row answered
  # with a 404.
  #
  # Upgraded before the install, because the image's own packages date from
  # its weekly build, and Termux supports no partial upgrade. A package
  # rebuilt against a new library soname but depending on that library
  # unversioned installs beside the image's old copy and fails to link at
  # run time. On a config file changed locally, such as chosen_mirrors above,
  # the upgrade keeps the local copy rather than stopping to ask.
  case "$(uname -m)" in
  aarch64) rust_std=rust-std-aarch64-linux-android ;;
  x86_64) rust_std=rust-std-x86-64-linux-android ;;
  *)
    echo "==> no rust-std package known for $(uname -m)" >&2
    exit 1
    ;;
  esac
  install_packages() {
    pkg upgrade -y -o Dpkg::Options::=--force-confdef \
      -o Dpkg::Options::=--force-confold &&
      pkg install -y --no-install-recommends chezmoi git jq mise nodejs npm rust \
        "$rust_std"
  }
  attempt=1
  until install_packages >/dev/null; do
    if [ "$attempt" -ge 4 ]; then
      echo '==> package install failed 4 times; giving up' >&2
      exit 1
    fi
    echo "==> package install failed; retrying in $((attempt * 30))s" >&2
    sleep $((attempt * 30))
    attempt=$((attempt + 1))
  done
fi

# pnpm installs the workspace test:turbo runs from. It comes from npm, as the
# device bootstrap installs it, rather than Termux's pnpm package: turbo spawns
# pnpm through gtb's pnpm-termux-shim, which runs the copy under
# $PREFIX/lib/node_modules. The version is package.json's devEngines pin.
if [ ! -d "$PREFIX/lib/node_modules/pnpm" ]; then
  npm install -g "pnpm@$(jq -r .devEngines.packageManager.version "$root/package.json")"
fi

export LD_PRELOAD="${LD_PRELOAD:-$PREFIX/lib/libtermux-exec.so}"
export MISE_TRUSTED_CONFIG_PATHS=$root

# A device has the real termux-keystore and it must win: the stub is a model
# (see test/stubs/termux-keystore), and a device run is what re-checks the
# claims it makes. Only prepended where there is nothing to shadow.
if ! command -v termux-keystore >/dev/null; then
  echo '==> no termux-keystore; using the stub (see test/stubs/termux-keystore)'
  stub_bin=$(mktemp -d)
  install -m 755 "$root/test/stubs/termux-keystore" "$stub_bin/termux-keystore"
  PATH="$stub_bin:$PATH"
  export PATH
fi

# hass_vault_test.sh resolves its subjects with a bare `chezmoi cat`, which needs
# a config to answer the hosttype prompt -- without one it fails under --no-tty
# and the suite skips as "not managed for this host". Written to the default path
# rather than passed with --config, so the suite needs no flag of its own.
#
# The prompt string is read out of the template, matching scripts/lint-templates.sh:
# hardcoding it here would drift silently the day it is reworded.
#
# lintSkipExternals is spliced into the data map because `chezmoi cat` realizes
# every .chezmoiexternal entry just to enumerate targets -- it downloads archives
# and SSH-clones repos, which offline fails on certificate verification long
# before it reaches the file being asked for. The guard already exists in
# .chezmoiexternal.yaml.tmpl for the template lint, which trips it with
# --override-data on its one call; setting it in the config covers every chezmoi
# invocation here instead.
config_tmpl=$root/home/.chezmoi.yaml.tmpl
if [ ! -s "$HOME/.config/chezmoi/chezmoi.yaml" ]; then
  hosttype_prompt=$(sed -n 's/.*promptChoiceOnce \. "hosttype" "\([^"]*\)".*/\1/p' "$config_tmpl")
  if [ -z "$hosttype_prompt" ]; then
    printf 'could not find the hosttype prompt in %s\n' "$config_tmpl" >&2
    exit 1
  fi
  mkdir -p "$HOME/.config/chezmoi"
  # Through a temporary file, so a render that dies partway leaves nothing
  # behind. Redirecting straight at the destination would create it before
  # writing to it, and a partial file is non-empty -- so the guard above would
  # trust it next time and chezmoi would read an invalid config. `set -o
  # pipefail` catches that within a single run, but this script is also meant to
  # be runnable by hand on a device, where $HOME survives to have a next time.
  #
  # personal, because hass-cli and its resolver are deployed on personal hosts
  # only -- an ewn config would make the suite skip as unmanaged.
  config_tmp=$(mktemp "$HOME/.config/chezmoi/chezmoi.yaml.XXXXXX")
  chezmoi execute-template --init --no-tty \
    --promptChoice "$hosttype_prompt=personal" --source "$root" \
    <"$config_tmpl" |
    sed '0,/^data:/s//data:\n  lintSkipExternals: true/' \
      >"$config_tmp"
  mv "$config_tmp" "$HOME/.config/chezmoi/chezmoi.yaml"
fi

# The copy leaves out .git, whose gitdir may be an unmounted host path, and the
# host's node_modules and dist, which hold the host platform's binaries.
#
# It gets a repository of its own instead: turbo works out a task's inputs
# through git, and without one hashes every file, the node_modules each install
# rewrites among them, so no task whose inputs span the root could hit its
# cache. Committing the copy gives git the tree's .gitignore to apply.
if [ ! -w "$root" ]; then
  work=$(mktemp -d)
  tar -C "$root" --exclude=./.git --exclude=./node_modules --exclude=./.turbo \
    --exclude=./dist -cf - . | tar -C "$work" -xf -
  git -C "$work" init -q
  git -C "$work" add -A
  git -C "$work" -c user.name=test-termux -c user.email=test-termux@localhost \
    commit -qm 'Copy of the tree under test'
  root=$work
  export MISE_TRUSTED_CONFIG_PATHS=$root
fi

cd "$root"
pnpm install --frozen-lockfile
exec mise run --skip-tools test:fast
