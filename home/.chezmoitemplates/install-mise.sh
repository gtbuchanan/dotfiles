# shellcheck shell=bash
# Installs mise at the release pinned in home/.chezmoidata/mise.yaml
# (Renovate-tracked), through the install.sh that release publishes. A release
# is immutable, so the pin fixes the installer, the archive it fetches and the
# checksums it verifies that archive against, which the installer carries for
# its own release. Fetched from the release rather than mise.run, which serves
# the newest installer.
#
# `before`, so mise exists by the time run_after_mise-install.sh materializes
# the tools pinned in the global conf.d fragments. A version bump changes the
# rendered script, so the next apply runs it again.
set -euo pipefail

version='{{ .mise_version }}'
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT

# To a file rather than a pipe, so a cut-off download fails before any of it
# runs.
curl -fsSL --proto '=https' --tlsv1.2 -o "$dir/install.sh" \
  "https://github.com/jdx/mise/releases/download/v$version/install.sh"

MISE_VERSION=$version \
  MISE_INSTALL_FROM_GITHUB=1 \
  MISE_INSTALL_HELP=0 \
  MISE_INSTALL_PATH="$HOME/.local/bin/mise" \
  MISE_INSTALL_SKIP_IF_EXISTS=1 \
  sh "$dir/install.sh"
