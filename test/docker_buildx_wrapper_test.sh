#!/usr/bin/env bash
#
# Tests for the Termux buildx plugin wrapper
# (home/dot_docker/cli-plugins/executable_docker-buildx), which launches the
# static buildx a chezmoi external fetches, naming Termux's CA bundle for it.
#
# The wrapper finds buildx under $HOME, so each test points HOME at a sandbox
# whose buildx stub records its arguments and the SSL_CERT_FILE it was given.
# The wrapper is run with `sh` rather than through its shebang, which names
# Termux's sh.
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2): each behavior is a `test_*`
# function, discovered and summarized by the framework. Deliberately no `set -e`
# -- errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly ROOT="$PWD"
readonly WRAPPER="$ROOT/home/dot_docker/cli-plugins/executable_docker-buildx"
readonly TERMUX_BUNDLE=/data/data/com.termux/files/usr/etc/tls/cert.pem

# --- harness ----------------------------------------------------------------

setUp() {
  SANDBOX=$(mktemp -d)
  mkdir -p "$SANDBOX/.local/share/buildx"
  cat >"$SANDBOX/.local/share/buildx/buildx" <<'STUB'
#!/usr/bin/env sh
for arg in "$@"; do printf '%s\n' "$arg"; done >"$HOME/buildx.args"
printf '%s\n' "${SSL_CERT_FILE-<unset>}" >"$HOME/buildx.cert"
exit "${STUB_EXIT:-0}"
STUB
  chmod +x "$SANDBOX/.local/share/buildx/buildx"
}

tearDown() {
  rm -rf "$SANDBOX"
}

run_wrapper() {
  HOME="$SANDBOX" sh "$WRAPPER" "$@"
}

# --- tests ------------------------------------------------------------------

test_names_the_termux_ca_bundle() {
  (unset SSL_CERT_FILE && run_wrapper version)

  assertEquals "$TERMUX_BUNDLE" "$(cat "$SANDBOX/buildx.cert" 2>/dev/null)"
}

test_keeps_a_ca_bundle_the_caller_named() {
  SSL_CERT_FILE=/custom/bundle.pem run_wrapper version

  assertEquals /custom/bundle.pem "$(cat "$SANDBOX/buildx.cert" 2>/dev/null)"
}

test_passes_arguments_through_unchanged() {
  run_wrapper imagetools inspect 'node:24 trixie'

  assertEquals "$(printf '%s\n' imagetools inspect 'node:24 trixie')" \
    "$(cat "$SANDBOX/buildx.args" 2>/dev/null)"
}

test_exits_with_the_status_of_buildx() {
  STUB_EXIT=3 run_wrapper version

  assertEquals 3 "$?"
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
