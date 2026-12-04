#!/usr/bin/env bash
#
# Tests for grafana-vault (home/dot_local/bin/executable_grafana-vault), which
# resolves Loki's address and a Grafana token from the Bitwarden vault for the
# logcli wrapper, and keeps them in a cache sealed to the Android hardware
# keystore so a query costs no fingerprint while the cache is warm.
#
# Read straight from home/ rather than rendered: it is a plain file. `bw` and
# the bw wrapper's `bw session key` are stubbed, so no vault is contacted and no
# prompt is raised. node's AES-256-GCM, jq and the sealed cache run for real.
#
# The keystore is the one thing that varies: the Android hardware keystore on a
# device, test/stubs/termux-keystore on the android CI leg (see
# hass_vault_test.sh for what that model reproduces). Off Termux the suite
# skips.
#
# GRAFANA_VAULT_KEY_ALIAS is the load-bearing isolation. The keystore is
# device-wide, so without a test alias the `reset` coverage below would delete
# the real hardware key.
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2): each behavior is a `test_*`
# function, discovered and summarized by the framework. Deliberately no `set -e`
# -- errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly ROOT=$PWD
readonly SOURCE="$ROOT/home/dot_local/bin/executable_grafana-vault"
readonly TEST_ALIAS=grafana-vault-kek-test

if [ "$(uname -o 2>/dev/null)" != "Android" ]; then
  echo "SKIP: grafana-vault is Termux-only (this is not Android)"
  exit 0
fi
for tool in termux-keystore jq node; do
  if ! command -v "$tool" >/dev/null; then
    echo "SKIP: $tool not available"
    exit 0
  fi
done

readonly SESSION='c3R1Yi1zZXNzaW9uLWtleQ=='
readonly GRAFANA='https://grafana.example'
readonly PROXY="$GRAFANA/api/datasources/proxy/uid/loki"
readonly TOKEN='glsa_stubTokenValue_0123456789'
readonly OTHER_TOKEN='glsa_otherTokenValue_9876543210'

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

oneTimeSetUp() {
  # Inherited from the developer's shell, these would point every test at
  # another item, key or window.
  unset GRAFANA_VAULT_ITEM GRAFANA_VAULT_IDLE_TIMEOUT

  SANDBOX=$(mktemp -d)
  BIN="$SANDBOX/bin"
  mkdir -p "$BIN/wrappers" "$SANDBOX/lib"
  cp "$SOURCE" "$BIN/grafana-vault"
  # Sourced from "$SCRIPT_DIR/../lib", so the sandbox mirrors ~/.local.
  cp "$ROOT/home/dot_local/lib/bw-vault-termux.sh" \
    "$ROOT/home/dot_local/lib/vault-cache-termux.sh" "$SANDBOX/lib/"

  export PATH="$BIN:$PATH"
  export XDG_STATE_HOME="$SANDBOX/state"
  export GRAFANA_VAULT_KEY_ALIAS="$TEST_ALIAS"
  export STUB_BW_LOG="$SANDBOX/bw.log"
  CACHE_FILE="$XDG_STATE_HOME/grafana-vault/cache.enc"
}

# Rewritten, and the cache and hardware key dropped, before every test, so no
# test inherits another's stubs or state.
setUp() {
  cat >"$BIN/wrappers/bw" <<STUB
#!/usr/bin/env bash
[ "\$1 \$2" = 'session key' ] || { echo "stub: unexpected bw \$*" >&2; exit 1; }
[ -z "\${STUB_VAULT_LOCKED:-}" ] || { echo "stub: vault locked" >&2; exit 1; }
printf '%s' '$SESSION'
STUB
  cat >"$BIN/bw" <<'STUB'
#!/usr/bin/env bash
printf 'argv=%s\n' "$*" >>"$STUB_BW_LOG"
[ "$1" = sync ] && exit 0
[ -n "${BW_SESSION:-}" ] || { echo "stub: no session" >&2; exit 1; }
printf '%s' "${STUB_ITEMS:-[]}"
STUB
  chmod +x "$BIN/bw" "$BIN/wrappers/bw"
  : >"$STUB_BW_LOG"
  rm -rf "$XDG_STATE_HOME/grafana-vault"
  termux-keystore delete "$TEST_ALIAS" 2>/dev/null
  return 0
}

oneTimeTearDown() {
  termux-keystore delete "$TEST_ALIAS" 2>/dev/null
  [ -n "${SANDBOX:-}" ] && rm -rf "$SANDBOX"
  return 0
}

# Runs grafana-vault with `bash` rather than its Termux shebang, taking leading
# NAME=value words as its environment.
run() { # env assignments, then args
  local -a envs=()
  while [ $# -gt 0 ] && [[ $1 =~ ^[A-Z_][A-Z0-9_]*= ]]; do
    envs+=("$1")
    shift
  done
  env ${envs[@]+"${envs[@]}"} bash "$BIN/grafana-vault" "$@"
}

seed_cache() { # $@ = extra env assignments
  run STUB_ITEMS="$(items_ok)" "$@" check >/dev/null 2>&1
}

key_exists() {
  termux-keystore list 2>/dev/null |
    jq -e --arg a "$TEST_ALIAS" 'map(select(.alias == $a)) | length > 0' >/dev/null
}

# --- credential -------------------------------------------------------------

test_credential_prints_the_proxy_address_then_the_token() {
  assertEquals "$PROXY"$'\n'"$TOKEN" \
    "$(run STUB_ITEMS="$(items_ok)" credential 2>/dev/null)"
}

test_credential_drops_a_trailing_slash_from_the_item_uri() {
  assertEquals "$PROXY"$'\n'"$TOKEN" \
    "$(run STUB_ITEMS="$(items "$(login_item Grafana "$TOKEN" "$GRAFANA/")")" \
      credential 2>/dev/null)"
}

# The point of the cache: a warm read needs neither the vault nor a prompt.
test_credential_serves_a_warm_cache_without_the_vault() {
  seed_cache
  : >"$STUB_BW_LOG"

  assertEquals "$PROXY"$'\n'"$TOKEN" "$(run STUB_ITEMS='[]' credential 2>/dev/null)"
  assertEquals 'no bw call' '' "$(cat "$STUB_BW_LOG")"
}

test_credential_resolves_again_once_the_idle_window_lapses() {
  seed_cache GRAFANA_VAULT_IDLE_TIMEOUT=0

  run STUB_ITEMS='[]' credential >/dev/null 2>&1
  assertNotEquals 'a lapsed cache is a miss' 0 $?
}

# Without the item query in the AAD, pointing GRAFANA_VAULT_ITEM at another item
# would keep serving the first item's token for the rest of the window.
test_credential_misses_when_the_item_query_changes() {
  seed_cache

  run GRAFANA_VAULT_ITEM='Grafana Lab' STUB_ITEMS='[]' credential >/dev/null 2>&1
  assertNotEquals 'another item is a miss' 0 $?
}

# A query that looks like an option must still be bound as a value: passed to
# jq as a positional, `-r` and `-S` are both parsed as flags and drop out.
test_credential_misses_when_an_option_like_query_changes() {
  seed_cache GRAFANA_VAULT_ITEM=-r

  run GRAFANA_VAULT_ITEM=-S STUB_ITEMS='[]' credential >/dev/null 2>&1
  assertNotEquals 'a cache filled for -r is a miss for -S' 0 $?
}

test_credential_refuses_a_non_https_item_uri() {
  local out
  out=$(run STUB_ITEMS="$(items "$(login_item Grafana "$TOKEN" http://grafana.example)")" \
    credential 2>/dev/null)
  assertNotEquals 'exits non-zero' 0 $?
  assertEquals 'prints nothing' '' "$out"
}

test_credential_fails_on_an_item_without_a_uri() {
  run STUB_ITEMS="$(items "$(login_item Grafana "$TOKEN" '')")" credential >/dev/null 2>&1
  assertNotEquals 'exits non-zero' 0 $?
}

# The search is a loose prefilter, so an item sharing the name without the
# field is an ordinary hit, not an ambiguity.
test_credential_ignores_matches_without_the_token_field() {
  assertContains "$(run STUB_ITEMS="$(items \
    "$(login_item 'Grafana admin')" \
    "$(login_item Grafana "$TOKEN")")" credential 2>/dev/null)" "$TOKEN"
}

test_credential_refuses_two_items_carrying_the_token() {
  local out
  out=$(run STUB_ITEMS="$(items \
    "$(login_item Grafana "$TOKEN")" \
    "$(login_item 'Grafana (old)' "$OTHER_TOKEN")")" credential 2>/dev/null)
  assertNotEquals 'exits non-zero' 0 $?
  assertEquals 'prints neither token' '' "$out"
}

test_credential_fails_on_an_empty_token_field() {
  run STUB_ITEMS="$(items "$(login_item Grafana '')")" credential >/dev/null 2>&1
  assertNotEquals 'exits non-zero' 0 $?
}

test_credential_fails_when_the_vault_will_not_unlock() {
  run STUB_VAULT_LOCKED=1 STUB_ITEMS="$(items_ok)" credential >/dev/null 2>&1
  assertNotEquals 'exits non-zero' 0 $?
}

test_credential_searches_the_default_item_name() {
  run STUB_ITEMS="$(items_ok)" credential >/dev/null 2>&1
  assertContains "$(cat "$STUB_BW_LOG")" 'argv=list items --search Grafana '
}

test_credential_searches_the_item_name_override() {
  run GRAFANA_VAULT_ITEM='Grafana Lab' STUB_ITEMS="$(items_ok)" credential >/dev/null 2>&1
  assertContains "$(cat "$STUB_BW_LOG")" 'argv=list items --search Grafana Lab '
}

# --- the cache at rest ------------------------------------------------------

test_cache_file_is_private() {
  seed_cache
  assertEquals 600 "$(stat -c %a "$CACHE_FILE")"
}

test_cache_file_holds_no_plaintext_token() {
  seed_cache
  assertNotContains "$(cat "$CACHE_FILE")" "$TOKEN"
}

# --- diagnostics ------------------------------------------------------------

test_bare_invocation_prints_no_token() {
  seed_cache
  local out
  out=$(run 2>&1)
  assertNotEquals 'exits non-zero' 0 $?
  assertNotContains "$out" "$TOKEN"
}

test_check_reports_the_token_length() {
  assertContains "$(run STUB_ITEMS="$(items_ok)" check 2>&1)" "token ${#TOKEN} chars"
}

# check is what an agent is pointed at precisely because of this.
test_check_never_emits_the_token() {
  assertNotContains "$(run STUB_ITEMS="$(items_ok)" check 2>&1)" "$TOKEN"
}

test_check_fails_when_nothing_resolves() {
  run STUB_ITEMS='[]' check >/dev/null 2>&1
  assertNotEquals 'exits non-zero' 0 $?
}

test_status_reports_an_empty_cache() {
  assertContains "$(run status 2>&1)" 'no cached credentials'
}

test_status_reports_a_warm_cache() {
  seed_cache
  assertContains "$(run status 2>&1)" 'cached credentials valid for'
}

test_status_touches_neither_the_vault_nor_the_key() {
  seed_cache
  : >"$STUB_BW_LOG"
  run STUB_VAULT_LOCKED=1 status >/dev/null 2>&1
  assertEquals 'no bw call' '' "$(cat "$STUB_BW_LOG")"
}

# A rotated token is still served from a warm cache until something discards
# it, which is what refresh is for.
test_refresh_picks_up_a_rotated_token() {
  seed_cache
  run STUB_ITEMS="$(items "$(login_item Grafana "$OTHER_TOKEN")")" refresh >/dev/null 2>&1

  assertContains "$(run STUB_ITEMS='[]' credential 2>/dev/null)" "$OTHER_TOKEN"
}

# Checked on the file, not on a failed read: once the key is gone a surviving
# file cannot be decrypted either, so a read alone cannot tell the two apart.
test_reset_removes_the_cache_file() {
  seed_cache
  run reset >/dev/null 2>&1

  assertFalse 'cache file removed' "[ -e '$CACHE_FILE' ]"
}

test_reset_drops_the_hardware_key() {
  seed_cache
  run reset >/dev/null 2>&1

  assertFalse 'key deleted' key_exists
}

test_unknown_command_is_rejected() {
  run frobnicate >/dev/null 2>&1
  assertNotEquals 'exits non-zero' 0 $?
}

# shellcheck source=/dev/null
. ./vendor/shunit2
