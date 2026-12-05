#!/usr/bin/env bash
#
# Tests for the release-download library (lib/release-download.sh), which the
# chezmoi install scripts source to download a release asset, verify it, and
# keep only the version they pinned.
#
# Each test sources the library into a subshell with a sandbox `curl` first on
# PATH. The stub serves each URL's last segment from a fixture directory, to
# wherever -o says or else stdout, and fails like `curl -f` when it is absent.
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2): each behavior is a `test_*`
# function, discovered and summarized by the framework. Deliberately no `set -e`
# -- errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly ROOT="$PWD"
readonly LIBRARY="$ROOT/lib/release-download.sh"

# A digest no fixture has, for the mismatch cases.
readonly WRONG_SUM=0000000000000000000000000000000000000000000000000000000000000000

# --- harness ----------------------------------------------------------------

setUp() {
  SANDBOX=$(mktemp -d)
  RELEASE="$SANDBOX/release"
  mkdir -p "$SANDBOX/bin" "$RELEASE"

  cat >"$SANDBOX/bin/curl" <<'STUB'
#!/usr/bin/env bash
out='' url=''
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out=$2; shift 2 ;;
    -*) shift ;;
    *) url=$1; shift ;;
  esac
done
src="$RELEASE_DIR/${url##*/}"
[ -f "$src" ] || exit 22
if [ -n "$out" ]; then cp "$src" "$out"; else cat "$src"; fi
STUB
  chmod +x "$SANDBOX/bin/curl"

  printf 'asset bytes\n' >"$RELEASE/asset"
  ASSET_SUM=$(sha256sum "$RELEASE/asset" | cut -d' ' -f1)
}

tearDown() {
  rm -rf "$SANDBOX"
}

# Runs its arguments as a command with the library sourced, the stub curl on
# PATH, and errexit on, as the install scripts run.
with_library() {
  (
    set -euo pipefail
    export PATH="$SANDBOX/bin:$PATH" RELEASE_DIR="$RELEASE"
    # shellcheck source=/dev/null
    . "$LIBRARY"
    "$@"
  ) 2>"$SANDBOX/stderr"
}

lookup() { # $1 = sums text, $2 = asset name
  printf '%b' "$1" | with_library release_sums_lookup "$2"
}

# --- release_sums_lookup ----------------------------------------------------

test_lookup_prints_the_digest_of_a_plain_entry() {
  assertEquals abc123 "$(lookup 'abc123  asset\n' asset)"
}

test_lookup_matches_a_binary_mode_entry() {
  assertEquals abc123 "$(lookup 'abc123 *asset\n' asset)"
}

test_lookup_matches_a_dot_slash_entry() {
  assertEquals abc123 "$(lookup 'abc123  ./asset\n' asset)"
}

test_lookup_ignores_an_asset_whose_name_extends_the_one_asked_for() {
  assertEquals abc123 \
    "$(lookup 'fff999  asset-musl\nabc123  asset\n' asset)"
}

test_lookup_lowercases_the_digest() {
  assertEquals abc123 "$(lookup 'ABC123  asset\n' asset)"
}

# PowerShell publishes hashes.sha256 as UTF-16LE with a BOM and CRLF endings.
# Through a file: a bash variable cannot hold the NUL bytes UTF-16 is made of.
test_lookup_reads_a_utf16_sums_file() {
  local line=$'ABC123 *asset\r\n' i
  {
    printf '\xff\xfe'
    for ((i = 0; i < ${#line}; i++)); do printf '%s\0' "${line:i:1}"; done
  } >"$SANDBOX/hashes.sha256"

  assertEquals abc123 \
    "$(with_library release_sums_lookup asset <"$SANDBOX/hashes.sha256")"
}

test_lookup_fails_when_no_entry_names_the_asset() {
  lookup 'abc123  other\n' asset >/dev/null
  assertNotEquals 0 "$?"
}

# --- release_fetch_verified -------------------------------------------------

test_fetch_installs_an_asset_matching_its_digest() {
  with_library release_fetch_verified https://example.test/asset \
    "$SANDBOX/out" "$ASSET_SUM"

  assertEquals 'asset bytes' "$(cat "$SANDBOX/out" 2>/dev/null)"
}

test_fetch_fails_on_a_digest_mismatch() {
  with_library release_fetch_verified https://example.test/asset \
    "$SANDBOX/out" "$WRONG_SUM"
  assertNotEquals 0 "$?"
}

test_fetch_leaves_an_existing_file_in_place_on_a_mismatch() {
  printf 'old\n' >"$SANDBOX/out"

  with_library release_fetch_verified https://example.test/asset \
    "$SANDBOX/out" "$WRONG_SUM"

  assertEquals old "$(cat "$SANDBOX/out")"
}

test_fetch_leaves_no_staging_file_on_a_mismatch() {
  with_library release_fetch_verified https://example.test/asset \
    "$SANDBOX/out" "$WRONG_SUM"

  assertEquals '' "$(find "$SANDBOX" -maxdepth 1 -name 'out*')"
}

# Git Bash on the Windows leg derives the execute bit from a file's name and
# contents rather than its mode, so chmod there leaves nothing to observe. No
# Windows host sources the library.
test_fetch_applies_the_mode_it_is_given() {
  case "$(uname -o 2>/dev/null)" in Msys | Cygwin) startSkipping ;; esac

  with_library release_fetch_verified https://example.test/asset \
    "$SANDBOX/out" "$ASSET_SUM" 755

  assertTrue 'not executable' "[ -x '$SANDBOX/out' ]"
}

test_fetch_fails_when_the_download_fails() {
  with_library release_fetch_verified https://example.test/missing \
    "$SANDBOX/out" "$ASSET_SUM"
  assertNotEquals 0 "$?"
}

# --- release_require_immutable ----------------------------------------------

test_immutable_release_passes() {
  printf '{"immutable":true}\n' >"$RELEASE/v1.0.0"

  with_library release_require_immutable owner/repo v1.0.0
  assertEquals 0 "$?"
}

test_mutable_release_fails() {
  printf '{"immutable":false}\n' >"$RELEASE/v1.0.0"

  with_library release_require_immutable owner/repo v1.0.0
  assertNotEquals 0 "$?"
}

# --- release_prune ----------------------------------------------------------

make_install_dir() {
  mkdir -p "$SANDBOX/dir/tool-2.0.0"
  touch "$SANDBOX/dir/tool-1.0.0" "$SANDBOX/dir/other"
  ln -s tool-2.0.0 "$SANDBOX/dir/tool"
}

test_prune_removes_other_versions() {
  make_install_dir

  with_library release_prune "$SANDBOX/dir" 'tool-*' tool-2.0.0

  assertFalse 'old version left' "[ -e '$SANDBOX/dir/tool-1.0.0' ]"
}

test_prune_keeps_the_named_version() {
  make_install_dir

  with_library release_prune "$SANDBOX/dir" 'tool-*' tool-2.0.0

  assertTrue 'kept version removed' "[ -d '$SANDBOX/dir/tool-2.0.0' ]"
}

# Checked with -e rather than -L: Git Bash's ln -s copies unless native
# symlinks are enabled, and what matters is that the entry survives.
test_prune_keeps_entries_outside_the_pattern() {
  make_install_dir

  with_library release_prune "$SANDBOX/dir" 'tool-*' tool-2.0.0

  assertTrue 'stable link removed' "[ -e '$SANDBOX/dir/tool' ]"
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
