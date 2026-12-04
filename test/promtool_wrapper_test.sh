#!/usr/bin/env bash
#
# Tests for the Termux promtool wrapper
# (home/dot_local/bin/wrappers/executable_promtool), which takes Grafana's
# address and token from grafana-vault and points `promtool query` at
# Prometheus through Grafana's data source proxy, handing the token over in an
# HTTP client config read from a file descriptor. How grafana-vault resolves
# and caches the credential is test/grafana_vault_test.sh's subject.
#
# Read straight from home/ rather than rendered: it is a plain file, so every
# CI leg can run it once its dependencies are stubbed. Each test builds its own
# sandbox:
#   home/.local/share/mise/shims/promtool
#                        writes its argv to promtool.args, one per line, the
#                        environment it saw to promtool.env, and the contents
#                        of whatever --http.config.file names to http.config
#   bin/grafana-vault    on PATH: logs its argv to vault.log and, for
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
readonly WRAPPER="$ROOT/home/dot_local/bin/wrappers/executable_promtool"

readonly TOKEN='glsa_stubTokenValue_0123456789'
readonly GRAFANA='https://grafana.example'
readonly PROXY="$GRAFANA/api/datasources/proxy/uid/prometheus"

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
  sh=$(command -v bash)
  mkdir -p "$sb/home/.local/share/mise/shims" "$sb/bin"

  cat >"$sb/bin/grafana-vault" <<STUB
#!$sh
printf '%s\n' "\$*" >>"$sb/vault.log"
[ "\$1" = credential ] || { echo "stub: unexpected grafana-vault \$*" >&2; exit 1; }
[ -z "\${STUB_VAULT_FAILS:-}" ] || { echo "stub: no credential" >&2; exit 1; }
printf '%s\n%s\n' '$GRAFANA' '$TOKEN'
STUB

  cat >"$sb/home/.local/share/mise/shims/promtool" <<STUB
#!$sh
for arg in "\$@"; do
  printf '%s\n' "\$arg"
  case \$arg in --http.config.file=*) cat "\${arg#*=}" >"$sb/http.config" ;; esac
done >"$sb/promtool.args"
env >"$sb/promtool.env"
STUB

  chmod +x "$sb/bin/grafana-vault" "$sb/home/.local/share/mise/shims/promtool"
  printf '%s\n' "$sb"
}

# Runs the wrapper in sandbox $1 with `bash` rather than its Termux shebang,
# taking leading NAME=value words as its environment.
run_wrapper() { # $1 = sandbox, then env assignments, then args
  local sb=$1
  shift
  local -a envs=()
  while [ $# -gt 0 ] && [[ $1 =~ ^[A-Z_][A-Z0-9_]*= ]]; do
    envs+=("$1")
    shift
  done
  env -u SSL_CERT_FILE \
    HOME="$sb/home" PATH="$sb/bin:$PATH" PREFIX=/termux/usr \
    ${envs[@]+"${envs[@]}"} \
    bash "$WRAPPER" "$@" 2>"$sb/stderr"
}

promtool_ran() { [ -e "$1/promtool.args" ]; }
# The argv promtool saw, minus the config flag, whose fd number is incidental.
promtool_args() {
  grep -v '^--http.config.file=' "$1/promtool.args" 2>/dev/null
}
promtool_env() { # $1 = sandbox, $2 = variable
  sed -n "s/^$2=//p" "$1/promtool.env" 2>/dev/null
}
http_config() { cat "$1/http.config" 2>/dev/null; }
vault_log() { cat "$1/vault.log" 2>/dev/null; }

# --- the server -------------------------------------------------------------

test_inserts_the_proxy_after_an_instant_query() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" query instant 'up{job="a b"}'

  assertEquals "$(printf '%s\n' query instant "$PROXY" 'up{job="a b"}')" \
    "$(promtool_args "$sb")"
}

test_inserts_the_proxy_after_a_range_query() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" query range up --step 1m

  assertEquals "$(printf '%s\n' query range "$PROXY" up --step 1m)" \
    "$(promtool_args "$sb")"
}

test_inserts_the_proxy_after_a_series_query() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" query series --match up

  assertEquals "$(printf '%s\n' query series "$PROXY" --match up)" \
    "$(promtool_args "$sb")"
}

test_inserts_the_proxy_after_a_labels_query() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" query labels job

  assertEquals "$(printf '%s\n' query labels "$PROXY" job)" \
    "$(promtool_args "$sb")"
}

# analyze takes the server as a flag rather than a positional.
test_passes_the_proxy_to_analyze_as_a_flag() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" query analyze --type histogram --match up

  assertEquals "$(printf '%s\n' query analyze "--server=$PROXY" --type histogram --match up)" \
    "$(promtool_args "$sb")"
}

test_refuses_a_server_flag() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" query analyze --server=https://elsewhere.example --match up

  assertNotEquals 'exits non-zero' 0 $?
  assertFalse 'promtool never runs' "promtool_ran '$sb'"
}

test_refuses_a_caller_http_config() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" query instant --http.config.file=/tmp/other.yml up

  assertNotEquals 'exits non-zero' 0 $?
  assertFalse 'promtool never runs' "promtool_ran '$sb'"
}

test_refuses_before_asking_for_the_credential() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" query analyze --server https://elsewhere.example

  assertEquals 'grafana-vault never asked' '' "$(vault_log "$sb")"
}

# --- the token --------------------------------------------------------------

test_hands_the_token_over_as_a_bearer_credential() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" query instant up

  assertEquals "$(printf 'authorization:\n  type: Bearer\n  credentials: %s' "'$TOKEN'")" \
    "$(http_config "$sb")"
}

# argv is visible in any process listing.
test_keeps_the_token_out_of_promtool_argv() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" query instant up

  assertNotContains "$(cat "$sb/promtool.args")" "$TOKEN"
}

test_keeps_the_token_out_of_promtool_environment() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" query instant up

  assertNotContains "$(cat "$sb/promtool.env")" "$TOKEN"
}

test_keeps_the_token_off_stdout() {
  local sb out
  sb=$(make_sandbox)
  out=$(run_wrapper "$sb" query instant up)

  assertNotContains "$out" "$TOKEN"
}

test_fails_when_grafana_vault_does() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_VAULT_FAILS=1 query instant up

  assertNotEquals 'exits non-zero' 0 $?
  assertFalse 'promtool never runs' "promtool_ran '$sb'"
}

# --- commands that need no token --------------------------------------------

# Most of promtool works on local files, so it must never cost a prompt.
test_passes_a_local_command_through_unchanged() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" check config prometheus.yml

  assertEquals "$(printf '%s\n' check config prometheus.yml)" \
    "$(cat "$sb/promtool.args")"
}

test_leaves_a_local_command_without_the_credential() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" check config prometheus.yml

  assertEquals 'grafana-vault never asked' '' "$(vault_log "$sb")"
}

test_leaves_query_help_without_the_credential() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" query instant --help

  assertEquals 'grafana-vault never asked' '' "$(vault_log "$sb")"
}

# --- running promtool -------------------------------------------------------

test_exits_with_the_status_of_promtool() {
  local sb
  sb=$(make_sandbox)
  printf 'exit 3\n' >>"$sb/home/.local/share/mise/shims/promtool"
  run_wrapper "$sb" query instant up

  assertEquals 3 $?
}

test_fails_when_promtool_is_not_installed() {
  local sb
  sb=$(make_sandbox)
  rm "$sb/home/.local/share/mise/shims/promtool"
  run_wrapper "$sb" query instant up

  assertEquals 'command-not-found status' 127 $?
}

# The stock Go build finds no CA roots on Android without it.
test_points_tls_at_the_termux_ca_bundle() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" query instant up

  assertEquals /termux/usr/etc/tls/cert.pem "$(promtool_env "$sb" SSL_CERT_FILE)"
}

test_keeps_a_ca_bundle_the_caller_chose() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" SSL_CERT_FILE=/custom/ca.pem query instant up

  assertEquals /custom/ca.pem "$(promtool_env "$sb" SSL_CERT_FILE)"
}

# shellcheck source=/dev/null
. ./vendor/shunit2
