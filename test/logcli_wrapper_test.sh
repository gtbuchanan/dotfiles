#!/usr/bin/env bash
#
# Tests for the Termux logcli wrapper
# (home/dot_local/bin/wrappers/executable_logcli), which takes Loki's address
# and a Grafana token from grafana-vault and hands them to logcli alone. How
# grafana-vault resolves and caches them is test/grafana_vault_test.sh's subject.
#
# Read straight from home/ rather than rendered: it is a plain file, so every
# CI leg can run it once its dependencies are stubbed. Each test builds its own
# sandbox:
#   home/.local/share/mise/shims/logcli
#                        writes its argv to logcli.args, one per line, and the
#                        environment it saw to logcli.env
#   bin/grafana-vault     on PATH: logs its argv to vault.log and, for
#                        `credential`, prints the address and token, or fails
#                        when $STUB_VAULT_FAILS is set
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2): each behavior is a `test_*`
# function, discovered and summarized by the framework. Deliberately no `set -e`
# -- errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly ROOT=$PWD
readonly WRAPPER="$ROOT/home/dot_local/bin/wrappers/executable_logcli"

readonly TOKEN='glsa_stubTokenValue_0123456789'
readonly GRAFANA='https://grafana.example'
readonly PROXY="$GRAFANA/api/datasources/proxy/uid/loki"

# --- harness ----------------------------------------------------------------

# Every sandbox lives under this one directory, so a single teardown removes
# them all without any test needing to clean up after itself.
oneTimeSetUp() {
  SANDBOXES=$(mktemp -d)
}

oneTimeTearDown() {
  [ -n "${SANDBOXES:-}" ] && rm -rf "$SANDBOXES"
  return 0
}

make_sandbox() {
  local sb sh
  sb=$(mktemp -d "$SANDBOXES/sb.XXXXXX")
  sh=$(command -v sh)
  mkdir -p "$sb/home/.local/share/mise/shims" "$sb/bin"

  cat >"$sb/bin/grafana-vault" <<STUB
#!$sh
printf '%s\n' "\$*" >>"$sb/vault.log"
[ "\$1" = credential ] || { echo "stub: unexpected grafana-vault \$*" >&2; exit 1; }
[ -z "\${STUB_VAULT_FAILS:-}" ] || { echo "stub: no credential" >&2; exit 1; }
printf '%s\n%s\n' '$GRAFANA' '$TOKEN'
STUB

  cat >"$sb/home/.local/share/mise/shims/logcli" <<STUB
#!$sh
for arg in "\$@"; do printf '%s\n' "\$arg"; done >"$sb/logcli.args"
env >"$sb/logcli.env"
STUB

  chmod +x "$sb/bin/grafana-vault" "$sb/home/.local/share/mise/shims/logcli"
  printf '%s\n' "$sb"
}

# Runs the wrapper in sandbox $1 with `bash` rather than its Termux shebang,
# taking leading NAME=value words as its environment. Variables the wrapper
# reads are cleared first, so a test sets one only when it is the subject,
# whatever the shell running the suite exports.
run_wrapper() { # $1 = sandbox, then env assignments, then args
  local sb=$1
  shift
  local -a envs=()
  while [ $# -gt 0 ] && [[ $1 =~ ^[A-Z_][A-Z0-9_]*= ]]; do
    envs+=("$1")
    shift
  done
  env -u LOKI_ADDR -u LOKI_BEARER_TOKEN -u SSL_CERT_FILE \
    HOME="$sb/home" PATH="$sb/bin:$PATH" PREFIX=/termux/usr \
    ${envs[@]+"${envs[@]}"} \
    bash "$WRAPPER" "$@" 2>"$sb/stderr"
}

logcli_ran() { [ -e "$1/logcli.args" ]; }
logcli_args() { cat "$1/logcli.args" 2>/dev/null; }
logcli_env() { # $1 = sandbox, $2 = variable
  sed -n "s/^$2=//p" "$1/logcli.env" 2>/dev/null
}
vault_log() { cat "$1/vault.log" 2>/dev/null; }

# --- passing through --------------------------------------------------------

test_passes_arguments_through_unchanged() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" query '{container="a b"}' --limit 5

  assertEquals "$(printf '%s\n' query '{container="a b"}' --limit 5)" \
    "$(logcli_args "$sb")"
}

test_exits_with_the_status_of_logcli() {
  local sb
  sb=$(make_sandbox)
  printf 'exit 3\n' >>"$sb/home/.local/share/mise/shims/logcli"
  run_wrapper "$sb" labels

  assertEquals 3 $?
}

test_fails_when_logcli_is_not_installed() {
  local sb
  sb=$(make_sandbox)
  rm "$sb/home/.local/share/mise/shims/logcli"
  run_wrapper "$sb" labels

  assertEquals 'command-not-found status' 127 $?
}

# --- the credential ---------------------------------------------------------

test_asks_grafana_vault_for_the_credential() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" labels

  assertEquals credential "$(vault_log "$sb")"
}

test_points_logcli_at_the_loki_proxy_under_the_grafana_address() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" labels

  assertEquals "$PROXY" "$(logcli_env "$sb" LOKI_ADDR)"
}

# The token belongs to one Grafana, so an address inherited from the caller
# must not redirect it.
test_overrides_an_inherited_loki_addr() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" LOKI_ADDR=https://elsewhere.example labels

  assertEquals "$PROXY" "$(logcli_env "$sb" LOKI_ADDR)"
}

test_hands_logcli_the_token_in_its_environment() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" labels

  assertEquals "$TOKEN" "$(logcli_env "$sb" LOKI_BEARER_TOKEN)"
}

# argv is visible in any process listing.
test_keeps_the_token_out_of_logcli_argv() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" labels

  assertNotContains "$(logcli_args "$sb")" "$TOKEN"
}

test_keeps_the_token_off_stdout() {
  local sb out
  sb=$(make_sandbox)
  out=$(run_wrapper "$sb" labels)

  assertNotContains "$out" "$TOKEN"
}

test_fails_when_grafana_vault_does() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_VAULT_FAILS=1 labels

  assertNotEquals 'exits non-zero' 0 $?
  assertFalse 'logcli never runs' "logcli_ran '$sb'"
}

test_fails_when_grafana_vault_is_missing() {
  local sb
  sb=$(make_sandbox)
  rm "$sb/bin/grafana-vault"
  run_wrapper "$sb" labels

  assertNotEquals 'exits non-zero' 0 $?
  assertFalse 'logcli never runs' "logcli_ran '$sb'"
}

# --- the address ------------------------------------------------------------

test_refuses_an_addr_flag() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" labels --addr https://elsewhere.example

  assertNotEquals 'exits non-zero' 0 $?
  assertFalse 'logcli never runs' "logcli_ran '$sb'"
}

test_refuses_an_addr_flag_given_with_equals() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" labels --addr=https://elsewhere.example

  assertFalse 'logcli never runs' "logcli_ran '$sb'"
}

test_refuses_an_addr_flag_before_asking_for_the_credential() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" --addr=https://elsewhere.example labels

  assertEquals 'grafana-vault never asked' '' "$(vault_log "$sb")"
}

# The stock Go build finds no CA roots on Android without it.
test_points_tls_at_the_termux_ca_bundle() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" labels

  assertEquals /termux/usr/etc/tls/cert.pem "$(logcli_env "$sb" SSL_CERT_FILE)"
}

test_keeps_a_ca_bundle_the_caller_chose() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" SSL_CERT_FILE=/custom/ca.pem labels

  assertEquals /custom/ca.pem "$(logcli_env "$sb" SSL_CERT_FILE)"
}

# --- commands that need no token --------------------------------------------

# A cold cache costs a fingerprint, so a command that never reaches Loki must
# not raise one.
test_leaves_help_without_the_credential() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" query --help

  assertEquals 'grafana-vault never asked' '' "$(vault_log "$sb")"
}

test_leaves_version_without_the_credential() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" --version

  assertEquals 'grafana-vault never asked' '' "$(vault_log "$sb")"
}

test_leaves_a_bare_invocation_without_the_credential() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb"

  assertEquals 'grafana-vault never asked' '' "$(vault_log "$sb")"
}

test_still_runs_logcli_for_help() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" --help

  assertEquals --help "$(logcli_args "$sb")"
}

# shellcheck source=/dev/null
. ./vendor/shunit2
