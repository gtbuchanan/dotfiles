#!/usr/bin/env bash
#
# Tests for the Linux and macOS mise installer (home/.chezmoitemplates/
# install-mise.sh, run by each OS's run_onchange_before_00-install-mise
# script), which installs the version pinned in home/.chezmoidata/mise.yaml
# through the install.sh that release publishes.
#
# Rendered with `chezmoi execute-template`, which consults no .chezmoiignore,
# so the suite runs on any host with chezmoi even though the script deploys
# only on Linux and macOS.
#
# Nothing real is reached. HOME points at a sandbox, and a `curl` stub serves
# a fake install.sh from a fixture directory and logs each URL. The fake
# records the environment it ran with, so what is asserted is which installer
# the script fetches and what it asks that installer to do; the installer's
# own behavior is upstream's to test.
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2): each behavior is a `test_*`
# function, discovered and summarized by the framework. Deliberately no `set -e`
# -- errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly ROOT="$PWD"
readonly SOURCE="$ROOT/home/.chezmoiscripts/linux/run_onchange_before_00-install-mise.sh.tmpl"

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
  VERSION=$(chezmoi execute-template --source "$ROOT/home" --no-tty \
    '{{ .mise_version }}')
}

oneTimeTearDown() {
  [ -n "${RENDERED:-}" ] && rm -f "$RENDERED"
}

setUp() {
  SANDBOX=$(mktemp -d)
  BIN="$SANDBOX/bin"
  RELEASE="$SANDBOX/release"
  CURL_LOG="$SANDBOX/curl.log"
  INSTALLER_ENV="$SANDBOX/installer.env"
  mkdir -p "$BIN" "$RELEASE"

  # Serves the file named by the URL's last segment from the fixture release,
  # to wherever -o says or else stdout, and fails like `curl -f` when absent.
  cat >"$BIN/curl" <<'STUB'
#!/usr/bin/env bash
out='' url=''
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out=$2; shift 2 ;;
    --proto) shift 2 ;;
    -*) shift ;;
    *) url=$1; shift ;;
  esac
done
echo "$url" >>"$CURL_LOG"
src="$RELEASE_DIR/${url##*/}"
[ -f "$src" ] || exit 22
if [ -n "$out" ]; then cp "$src" "$out"; else cat "$src"; fi
STUB
  chmod +x "$BIN/curl"
}

tearDown() {
  [ -n "${SANDBOX:-}" ] && rm -rf "$SANDBOX"
}

# Publishes an install.sh that records the MISE_ variables it ran with.
publish_installer() {
  cat >"$RELEASE/install.sh" <<'FAKE'
env | grep '^MISE_' | sort >"$INSTALLER_ENV"
FAKE
}

run_installer() {
  HOME="$SANDBOX" \
    PATH="$BIN:$PATH" \
    CURL_LOG="$CURL_LOG" \
    RELEASE_DIR="$RELEASE" \
    INSTALLER_ENV="$INSTALLER_ENV" \
    CHEZMOI_WORKING_TREE="$ROOT" \
    bash "$RENDERED" >/dev/null 2>&1
}

# The value the installer ran with for variable $1, or nothing.
installer_saw() {
  sed -n "s/^$1=//p" "$INSTALLER_ENV" 2>/dev/null
}

# --- behavior ---------------------------------------------------------------

test_fetches_the_installer_from_the_pinned_release() {
  publish_installer

  run_installer
  assertEquals 'installer URL' \
    "https://github.com/jdx/mise/releases/download/v$VERSION/install.sh" \
    "$(head -n 1 "$CURL_LOG")"
}

test_runs_the_installer() {
  publish_installer

  run_installer
  assertEquals 'exit status' 0 $?
  assertTrue 'installer ran' "[ -s '$INSTALLER_ENV' ]"
}

test_asks_for_the_pinned_version() {
  publish_installer

  run_installer
  assertEquals 'MISE_VERSION' "$VERSION" "$(installer_saw MISE_VERSION)"
}

test_installs_into_the_local_bin() {
  publish_installer

  run_installer
  assertEquals 'MISE_INSTALL_PATH' "$SANDBOX/.local/bin/mise" \
    "$(installer_saw MISE_INSTALL_PATH)"
}

test_skips_a_matching_install() {
  publish_installer

  run_installer
  assertEquals 'MISE_INSTALL_SKIP_IF_EXISTS' 1 \
    "$(installer_saw MISE_INSTALL_SKIP_IF_EXISTS)"
}

test_downloads_only_from_github() {
  publish_installer

  run_installer
  assertEquals 'MISE_INSTALL_FROM_GITHUB' 1 \
    "$(installer_saw MISE_INSTALL_FROM_GITHUB)"
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
