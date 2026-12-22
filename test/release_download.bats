#!/usr/bin/env bats
#
# Tests for the release-download library (lib/release-download.sh), which the
# chezmoi install scripts source to download a release asset, verify it, and
# keep only the version they pinned.
#
# Each test sources the library into a subshell with a sandbox `curl` first on
# PATH. The stub serves each URL's last segment from a fixture directory, to
# wherever -o says or else stdout, and fails like `curl -f` when it is absent.

bats_load_library bats-support
bats_load_library bats-assert

LIBRARY="$BATS_TEST_DIRNAME/../lib/release-download.sh"
SANDBOX="$BATS_TEST_TMPDIR"
RELEASE="$SANDBOX/release"

# A digest no fixture has, for the mismatch cases.
WRONG_SUM=0000000000000000000000000000000000000000000000000000000000000000

# Stubs curl and publishes the asset, setting ASSET_SUM to its digest.
make_release() {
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

make_install_dir() {
  mkdir -p "$SANDBOX/dir/tool-2.0.0"
  touch "$SANDBOX/dir/tool-1.0.0" "$SANDBOX/dir/other"
  ln -s tool-2.0.0 "$SANDBOX/dir/tool"
}

# --- release_sums_lookup ----------------------------------------------------

@test "lookup prints the digest of a plain entry" {
  run lookup 'abc123  asset\n' asset
  assert_output abc123
}

@test "lookup matches a binary-mode entry" {
  run lookup 'abc123 *asset\n' asset
  assert_output abc123
}

@test "lookup matches a dot-slash entry" {
  run lookup 'abc123  ./asset\n' asset
  assert_output abc123
}

@test "lookup ignores an asset whose name extends the one asked for" {
  run lookup 'fff999  asset-musl\nabc123  asset\n' asset
  assert_output abc123
}

@test "lookup lowercases the digest" {
  run lookup 'ABC123  asset\n' asset
  assert_output abc123
}

# PowerShell publishes hashes.sha256 as UTF-16LE with a BOM and CRLF endings.
# Through a file: a bash variable cannot hold the NUL bytes UTF-16 is made of.
@test "lookup reads a UTF-16 sums file" {
  local line=$'ABC123 *asset\r\n' i
  {
    printf '\xff\xfe'
    for ((i = 0; i < ${#line}; i++)); do printf '%s\0' "${line:i:1}"; done
  } >"$SANDBOX/hashes.sha256"

  run with_library release_sums_lookup asset <"$SANDBOX/hashes.sha256"
  assert_output abc123
}

@test "lookup fails when no entry names the asset" {
  run lookup 'abc123  other\n' asset
  assert_failure
}

# --- release_fetch_verified -------------------------------------------------

@test "fetch installs an asset matching its digest" {
  make_release
  with_library release_fetch_verified https://example.test/asset \
    "$SANDBOX/out" "$ASSET_SUM"

  run cat "$SANDBOX/out"
  assert_output 'asset bytes'
}

@test "fetch fails on a digest mismatch" {
  make_release
  run with_library release_fetch_verified https://example.test/asset \
    "$SANDBOX/out" "$WRONG_SUM"

  assert_failure
}

@test "fetch leaves an existing file in place on a mismatch" {
  make_release
  printf 'old\n' >"$SANDBOX/out"

  run with_library release_fetch_verified https://example.test/asset \
    "$SANDBOX/out" "$WRONG_SUM"

  run cat "$SANDBOX/out"
  assert_output old
}

@test "fetch leaves no staging file on a mismatch" {
  make_release
  run with_library release_fetch_verified https://example.test/asset \
    "$SANDBOX/out" "$WRONG_SUM"

  run find "$SANDBOX" -maxdepth 1 -name 'out*'
  assert_output ''
}

# Git Bash on the Windows leg derives the execute bit from a file's name and
# contents rather than its mode, so chmod there leaves nothing to observe. No
# Windows host sources the library.
@test "fetch applies the mode it is given" {
  case "$(uname -o 2>/dev/null)" in
  Msys | Cygwin) skip 'Git Bash derives the execute bit rather than storing it' ;;
  esac
  make_release

  with_library release_fetch_verified https://example.test/asset \
    "$SANDBOX/out" "$ASSET_SUM" 755

  assert [ -x "$SANDBOX/out" ]
}

@test "fetch fails when the download fails" {
  make_release
  run with_library release_fetch_verified https://example.test/missing \
    "$SANDBOX/out" "$ASSET_SUM"

  assert_failure
}

# --- release_require_immutable ----------------------------------------------

@test "an immutable release passes" {
  make_release
  printf '{"immutable":true}\n' >"$RELEASE/v1.0.0"

  run with_library release_require_immutable owner/repo v1.0.0
  assert_success
}

@test "a mutable release fails" {
  make_release
  printf '{"immutable":false}\n' >"$RELEASE/v1.0.0"

  run with_library release_require_immutable owner/repo v1.0.0
  assert_failure
}

# --- release_prune ----------------------------------------------------------

@test "prune removes other versions" {
  make_install_dir

  with_library release_prune "$SANDBOX/dir" 'tool-*' tool-2.0.0

  refute [ -e "$SANDBOX/dir/tool-1.0.0" ]
}

@test "prune keeps the named version" {
  make_install_dir

  with_library release_prune "$SANDBOX/dir" 'tool-*' tool-2.0.0

  assert [ -d "$SANDBOX/dir/tool-2.0.0" ]
}

# Checked with -e rather than -L: Git Bash's ln -s copies unless native
# symlinks are enabled, and what matters is that the entry survives.
@test "prune keeps entries outside the pattern" {
  make_install_dir

  with_library release_prune "$SANDBOX/dir" 'tool-*' tool-2.0.0

  assert [ -e "$SANDBOX/dir/tool" ]
}
