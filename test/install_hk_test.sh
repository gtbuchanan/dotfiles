#!/usr/bin/env bash
#
# Tests for the Termux hk and pkl installer
# (home/.chezmoiscripts/android/run_onchange_after_install-hk.sh.tmpl), which
# installs both at the versions pinned in home/.chezmoidata/hk.yaml.
#
# Neither release publishes a checksum the script can verify, so it relies on
# each being immutable: the pinned tag cannot move and its assets cannot be
# replaced. What is asserted is that it checks that property before installing.
#
# Rendered with `chezmoi execute-template`, which consults no .chezmoiignore,
# so the suite runs on any host with chezmoi even though the script deploys
# only on Termux.
#
# Nothing real is reached. A `curl` stub serves each URL's last segment from a
# fixture directory: the release API's JSON lands under the tag name (hk's
# carries a `v`, pkl's does not, so the two never collide), beside the hk
# tarball and the pkl binary. `grun` is a no-op.
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2): each behavior is a `test_*`
# function, discovered and summarized by the framework. Deliberately no `set -e`
# -- errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly ROOT="$PWD"
readonly SOURCE="$ROOT/home/.chezmoiscripts/android/run_onchange_after_install-hk.sh.tmpl"

if ! command -v chezmoi >/dev/null 2>&1; then
  echo "SKIP: chezmoi not available"
  exit 0
fi

# --- harness ----------------------------------------------------------------

oneTimeSetUp() {
  RENDERED=$(mktemp)
  if ! chezmoi execute-template --source "$ROOT/home" --no-tty \
    <"$SOURCE" >"$RENDERED" 2>/dev/null; then
    fail "could not render $SOURCE"
  fi
  HK_VERSION=$(chezmoi execute-template --source "$ROOT/home" --no-tty \
    '{{ .hk_version }}')
  PKL_VERSION=$(chezmoi execute-template --source "$ROOT/home" --no-tty \
    '{{ .pkl_version }}')
}

oneTimeTearDown() {
  [ -n "${RENDERED:-}" ] && rm -f "$RENDERED"
}

setUp() {
  SANDBOX=$(mktemp -d)
  BIN="$SANDBOX/bin"
  RELEASE="$SANDBOX/release"
  mkdir -p "$BIN" "$RELEASE"

  # Serves the file named by the URL's last segment from the fixture release,
  # to wherever -o says or else stdout, and fails like `curl -f` when absent.
  cat >"$BIN/curl" <<'STUB'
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

  printf '#!/usr/bin/env bash\nexit 0\n' >"$BIN/grun"
  chmod +x "$BIN/"*

  mkdir "$SANDBOX/tarball"
  printf 'hk\n' >"$SANDBOX/tarball/hk"
  tar -czf "$RELEASE/hk-aarch64-unknown-linux-musl.tar.gz" -C "$SANDBOX/tarball" hk
  printf 'pkl\n' >"$RELEASE/pkl-linux-aarch64"
}

tearDown() {
  [ -n "${SANDBOX:-}" ] && rm -rf "$SANDBOX"
}

# Publishes the release API's answer for tag $1, with `immutable` set to $2.
publish_release() {
  printf '{"tag_name":"%s","immutable":%s}\n' "$1" "$2" >"$RELEASE/$1"
}

run_installer() {
  HOME="$SANDBOX" \
    PATH="$BIN:$PATH" \
    RELEASE_DIR="$RELEASE" \
    bash "$RENDERED" >/dev/null 2>&1
}

hk_installed() { [ -e "$SANDBOX/.local/share/hk/hk-$HK_VERSION" ]; }
pkl_installed() { [ -e "$SANDBOX/.local/share/pkl/pkl-$PKL_VERSION" ]; }

# --- behavior: hk -----------------------------------------------------------

test_installs_an_immutable_hk_release() {
  publish_release "v$HK_VERSION" true
  publish_release "$PKL_VERSION" true

  run_installer
  assertTrue 'hk installed' hk_installed
}

test_fails_on_a_mutable_hk_release() {
  publish_release "v$HK_VERSION" false
  publish_release "$PKL_VERSION" true

  run_installer
  assertNotEquals 'exit status' 0 $?
}

test_does_not_install_a_mutable_hk_release() {
  publish_release "v$HK_VERSION" false
  publish_release "$PKL_VERSION" true

  run_installer
  assertFalse 'hk installed' hk_installed
}

# --- behavior: pkl ----------------------------------------------------------

test_installs_an_immutable_pkl_release() {
  publish_release "v$HK_VERSION" true
  publish_release "$PKL_VERSION" true

  run_installer
  assertTrue 'pkl installed' pkl_installed
}

test_fails_on_a_mutable_pkl_release() {
  publish_release "v$HK_VERSION" true
  publish_release "$PKL_VERSION" false

  run_installer
  assertNotEquals 'exit status' 0 $?
}

test_does_not_install_a_mutable_pkl_release() {
  publish_release "v$HK_VERSION" true
  publish_release "$PKL_VERSION" false

  run_installer
  assertFalse 'pkl installed' pkl_installed
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
