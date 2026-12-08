#!/data/data/com.termux/files/usr/bin/bash
# Builds the repo's Rust binaries and installs them under ~, through the
# install:binaries mise task, which holds the logic every OS shares. It runs
# on every apply, and the task leaves the rebuild decision to turbo and
# Cargo, so an unchanged tree costs a cache hit.
#
# The working tree comes from $CHEZMOI_WORKING_TREE rather than a rendered
# path, so applying from another checkout builds that checkout.
#
# A before script, so a failed build aborts the apply before settings.json
# runs a missing binary. zz- sorts it after the bootstraps it needs.

set -euo pipefail

exec mise -C "$CHEZMOI_WORKING_TREE" run --quiet install:binaries
