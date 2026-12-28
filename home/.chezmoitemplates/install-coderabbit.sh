# shellcheck shell=bash
# Installs the CodeRabbit CLI at the release pinned in
# home/.chezmoidata/coderabbit.yaml (Renovate-tracked), through the install.sh
# that release publishes. It verifies a signature over the release's
# SHA256SUMS before extracting. See docs/coderabbit.md.
set -euo pipefail
version='{{ .coderabbit_version }}'
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
curl -fsSL --proto '=https' --tlsv1.2 -o "$dir/install.sh" \
  "https://cli.coderabbit.ai/releases/$version/install.sh"
# With ~/.local/bin missing from PATH, as on a first apply, the installer
# appends an export to a chezmoi-managed shell profile. Its login prompt is
# skipped by flag, and its skills prompt by stdout not being a terminal. A
# plain >&2 would point stdout at whatever terminal stderr is on, so the
# output goes through a pipe instead.
PATH="$HOME/.local/bin:$PATH" CODERABBIT_VERSION=$version CR_CLI_SKIP_LOGIN=1 \
  sh "$dir/install.sh" </dev/null | cat >&2
