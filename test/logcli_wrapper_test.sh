#!/usr/bin/env bash
#
# Tests for the Termux logcli wrapper
# (home/dot_local/bin/wrappers/executable_logcli), which reads a Grafana
# service-account token out of the Bitwarden vault and hands it to logcli
# alone, pointed at Loki through Grafana's data source proxy.
#
# Read straight from home/ rather than rendered: it is a plain file, so every
# CI leg can run it once its Termux dependencies are stubbed. Each test builds
# its own sandbox mirroring ~/.local, since the wrapper finds the vault library
# and the bw wrapper by its own directory and logcli by HOME:
#   home/.local/bin/wrappers/logcli    the wrapper under test
#   home/.local/bin/wrappers/bw        `bw session key` alone; prints SESSION,
#                                      or fails when $STUB_VAULT_LOCKED is set
#   home/.local/lib/bw-vault-termux.sh the real library
#   home/.local/share/mise/shims/logcli
#                                      writes its argv to logcli.args, one per
#                                      line, and the environment it saw to
#                                      logcli.env
#   bin/bw                             on PATH: logs each call to bw.log and
#                                      prints $STUB_ITEMS for `list`
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2): each behavior is a `test_*`
# function, discovered and summarized by the framework. Deliberately no `set -e`
# -- errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly ROOT=$PWD
readonly WRAPPER="$ROOT/home/dot_local/bin/wrappers/executable_logcli"
readonly LIB="$ROOT/home/dot_local/lib/bw-vault-termux.sh"

if ! command -v jq >/dev/null; then
  echo "SKIP: jq not available"
  exit 0
fi

readonly SESSION='c3R1Yi1zZXNzaW9uLWtleQ=='
readonly TOKEN='glsa_stubTokenValue_0123456789'
readonly OTHER_TOKEN='glsa_otherTokenValue_9876543210'
readonly GRAFANA='https://grafana.example'
readonly PROXY="$GRAFANA/api/datasources/proxy/uid/loki"

# --- fixtures ---------------------------------------------------------------

# A login item as `bw list items` returns one: the token in a hidden custom
# field when given one, and Grafana's address as its login URI, which an empty
# $3 leaves out.
login_item() { # $1 = name, $2 = token field value (optional), $3 = URI
  local fields='[]'
  [ $# -gt 1 ] && fields=$(jq -cn --arg token "$2" \
    '[{name: "Loki Token", value: $token, type: 1}]')
  jq -cn --arg name "$1" --arg uri "${3-$GRAFANA}" --argjson fields "$fields" \
    '{type: 1, name: $name, fields: $fields,
      login: {uris: (if $uri == "" then [] else [{uri: $uri}] end)}}'
}

items() { # $@ = items as JSON objects
  local IFS=,
  printf '[%s]' "$*"
}

items_ok() { items "$(login_item Grafana "$TOKEN")"; }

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
  mkdir -p "$sb/home/.local/bin/wrappers" "$sb/home/.local/lib" \
    "$sb/home/.local/share/mise/shims" "$sb/bin"

  cp "$WRAPPER" "$sb/home/.local/bin/wrappers/logcli"
  cp "$LIB" "$sb/home/.local/lib/bw-vault-termux.sh"

  cat >"$sb/home/.local/bin/wrappers/bw" <<STUB
#!$sh
[ "\$1 \$2" = 'session key' ] || { echo "stub: unexpected bw \$*" >&2; exit 1; }
[ -z "\${STUB_VAULT_LOCKED:-}" ] || { echo "stub: vault locked" >&2; exit 1; }
printf '%s' '$SESSION'
STUB

  cat >"$sb/bin/bw" <<STUB
#!$sh
printf 'argv=%s session=%s\n' "\$*" "\${BW_SESSION:-}" >>"$sb/bw.log"
[ "\$1" = sync ] && exit 0
[ -n "\${BW_SESSION:-}" ] || { echo "stub: no session" >&2; exit 1; }
printf '%s' "\${STUB_ITEMS:-[]}"
STUB

  cat >"$sb/home/.local/share/mise/shims/logcli" <<STUB
#!$sh
for arg in "\$@"; do printf '%s\n' "\$arg"; done >"$sb/logcli.args"
env >"$sb/logcli.env"
STUB

  chmod +x "$sb/home/.local/bin/wrappers/"* "$sb/bin/bw" \
    "$sb/home/.local/share/mise/shims/logcli"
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
  env -u BW_SESSION -u LOKI_ADDR -u LOKI_BEARER_TOKEN -u SSL_CERT_FILE \
    -u LOGCLI_VAULT_ITEM \
    HOME="$sb/home" PATH="$sb/bin:$PATH" PREFIX=/termux/usr \
    ${envs[@]+"${envs[@]}"} \
    bash "$sb/home/.local/bin/wrappers/logcli" "$@" 2>"$sb/stderr"
}

logcli_ran() { [ -e "$1/logcli.args" ]; }
logcli_args() { cat "$1/logcli.args" 2>/dev/null; }
logcli_env() { # $1 = sandbox, $2 = variable
  sed -n "s/^$2=//p" "$1/logcli.env" 2>/dev/null
}
bw_log() { cat "$1/bw.log" 2>/dev/null; }

# --- passing through --------------------------------------------------------

test_passes_arguments_through_unchanged() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items_ok)" query '{container="a b"}' --limit 5

  assertEquals "$(printf '%s\n' query '{container="a b"}' --limit 5)" \
    "$(logcli_args "$sb")"
}

test_exits_with_the_status_of_logcli() {
  local sb
  sb=$(make_sandbox)
  printf 'exit 3\n' >>"$sb/home/.local/share/mise/shims/logcli"
  run_wrapper "$sb" STUB_ITEMS="$(items_ok)" labels

  assertEquals 3 $?
}

test_fails_when_logcli_is_not_installed() {
  local sb
  sb=$(make_sandbox)
  rm "$sb/home/.local/share/mise/shims/logcli"
  run_wrapper "$sb" STUB_ITEMS="$(items_ok)" labels

  assertEquals 'command-not-found status' 127 $?
}

# --- pointing at Loki -------------------------------------------------------

test_points_logcli_at_the_grafana_proxy() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items_ok)" labels

  assertEquals "$PROXY" "$(logcli_env "$sb" LOKI_ADDR)"
}

# The token belongs to this Grafana, so an address inherited from the caller
# must not redirect it.
test_overrides_an_inherited_loki_addr() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" LOKI_ADDR=https://elsewhere.example STUB_ITEMS="$(items_ok)" labels

  assertEquals "$PROXY" "$(logcli_env "$sb" LOKI_ADDR)"
}

test_drops_a_trailing_slash_from_the_item_uri() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items "$(login_item Grafana "$TOKEN" "$GRAFANA/")")" labels

  assertEquals "$PROXY" "$(logcli_env "$sb" LOKI_ADDR)"
}

# A bearer token over cleartext is worth failing over, however the item came to
# hold an http:// address.
test_refuses_a_non_https_item_uri() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items "$(login_item Grafana "$TOKEN" http://grafana.example)")" labels

  assertNotEquals 'exits non-zero' 0 $?
  assertFalse 'logcli never runs' "logcli_ran '$sb'"
}

test_fails_on_an_item_without_a_uri() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items "$(login_item Grafana "$TOKEN" '')")" labels

  assertNotEquals 'exits non-zero' 0 $?
  assertFalse 'logcli never runs' "logcli_ran '$sb'"
}

test_refuses_an_addr_flag() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items_ok)" labels --addr https://elsewhere.example

  assertNotEquals 'exits non-zero' 0 $?
  assertFalse 'logcli never runs' "logcli_ran '$sb'"
}

test_refuses_an_addr_flag_given_with_equals() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items_ok)" labels --addr=https://elsewhere.example

  assertFalse 'logcli never runs' "logcli_ran '$sb'"
}

test_refuses_an_addr_flag_before_reading_the_vault() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items_ok)" --addr=https://elsewhere.example labels

  assertEquals 'no bw call' '' "$(bw_log "$sb")"
}

# The stock Go build finds no CA roots on Android without it.
test_points_tls_at_the_termux_ca_bundle() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items_ok)" labels

  assertEquals /termux/usr/etc/tls/cert.pem "$(logcli_env "$sb" SSL_CERT_FILE)"
}

test_keeps_a_ca_bundle_the_caller_chose() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" SSL_CERT_FILE=/custom/ca.pem STUB_ITEMS="$(items_ok)" labels

  assertEquals /custom/ca.pem "$(logcli_env "$sb" SSL_CERT_FILE)"
}

# --- the token --------------------------------------------------------------

test_hands_logcli_the_token_in_its_environment() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items_ok)" labels

  assertEquals "$TOKEN" "$(logcli_env "$sb" LOKI_BEARER_TOKEN)"
}

# argv is visible in any process listing.
test_keeps_the_token_out_of_logcli_argv() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items_ok)" labels

  assertNotContains "$(logcli_args "$sb")" "$TOKEN"
}

test_keeps_the_token_off_stdout() {
  local sb out
  sb=$(make_sandbox)
  out=$(run_wrapper "$sb" STUB_ITEMS="$(items_ok)" labels)

  assertNotContains "$out" "$TOKEN"
}

test_keeps_the_session_away_from_logcli() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items_ok)" labels

  assertEquals 'no BW_SESSION' '' "$(logcli_env "$sb" BW_SESSION)"
}

test_searches_the_default_item_name() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items_ok)" labels

  assertContains "$(bw_log "$sb")" 'argv=list items --search Grafana '
}

test_searches_the_item_name_override() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" LOGCLI_VAULT_ITEM='Grafana Lab' STUB_ITEMS="$(items_ok)" labels

  assertContains "$(bw_log "$sb")" 'argv=list items --search Grafana Lab '
}

# The search is a loose prefilter, so an item sharing the name without the
# field is an ordinary hit, not an ambiguity.
test_ignores_matches_without_the_token_field() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items \
    "$(login_item 'Grafana admin')" \
    "$(login_item Grafana "$TOKEN")")" labels

  assertEquals "$TOKEN" "$(logcli_env "$sb" LOKI_BEARER_TOKEN)"
}

test_refuses_two_items_carrying_the_token() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items \
    "$(login_item Grafana "$TOKEN")" \
    "$(login_item 'Grafana (old)' "$OTHER_TOKEN")")" labels

  assertNotEquals 'exits non-zero' 0 $?
  assertFalse 'logcli never runs' "logcli_ran '$sb'"
}

test_fails_without_an_item_carrying_the_token() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items "$(login_item Grafana)")" labels

  assertNotEquals 'exits non-zero' 0 $?
  assertFalse 'logcli never runs' "logcli_ran '$sb'"
}

test_fails_on_an_empty_token_field() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items "$(login_item Grafana '')")" labels

  assertFalse 'logcli never runs' "logcli_ran '$sb'"
}

test_fails_when_the_vault_will_not_unlock() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_VAULT_LOCKED=1 STUB_ITEMS="$(items_ok)" labels

  assertNotEquals 'exits non-zero' 0 $?
  assertFalse 'logcli never runs' "logcli_ran '$sb'"
}

# --- commands that need no token --------------------------------------------

# Each vault read costs a fingerprint, so a command that never reaches Loki
# must not raise one.
test_leaves_help_without_the_vault() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items_ok)" query --help

  assertEquals 'no bw call' '' "$(bw_log "$sb")"
}

test_leaves_version_without_the_vault() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items_ok)" --version

  assertEquals 'no bw call' '' "$(bw_log "$sb")"
}

test_leaves_a_bare_invocation_without_the_vault() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items_ok)"

  assertEquals 'no bw call' '' "$(bw_log "$sb")"
}

test_still_runs_logcli_for_help() {
  local sb
  sb=$(make_sandbox)
  run_wrapper "$sb" STUB_ITEMS="$(items_ok)" --help

  assertEquals --help "$(logcli_args "$sb")"
}

# shellcheck source=/dev/null
. ./vendor/shunit2
