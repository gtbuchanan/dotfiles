#!/usr/bin/env bash
#
# Tests for the Linux and macOS CodeRabbit CLI installer (home/.chezmoitemplates/
# install-coderabbit.sh, run by each OS's run_onchange_after_coderabbit-install
# script), which installs the version pinned in home/.chezmoidata/coderabbit.yaml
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
readonly SOURCE="$ROOT/home/.chezmoiscripts/linux/run_onchange_after_coderabbit-install.sh.tmpl"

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
    '{{ .coderabbit_version }}')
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
  STDOUT="$SANDBOX/stdout"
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

# Publishes an install.sh that records the CODERABBIT_ and CR_ variables and
# the PATH it ran with, and prints to stdout as the real one does.
publish_installer() {
  cat >"$RELEASE/install.sh" <<'FAKE'
{ env | grep -E '^(CODERABBIT|CR)_' | sort; echo "PATH=$PATH"; } >"$INSTALLER_ENV"
echo 'Installation complete'
FAKE
}

run_installer() {
  HOME="$SANDBOX" \
    PATH="$BIN:$PATH" \
    CURL_LOG="$CURL_LOG" \
    RELEASE_DIR="$RELEASE" \
    INSTALLER_ENV="$INSTALLER_ENV" \
    bash "$RENDERED" >"$STDOUT" 2>/dev/null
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
    "https://cli.coderabbit.ai/releases/$VERSION/install.sh" \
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
  assertEquals 'CODERABBIT_VERSION' "$VERSION" \
    "$(installer_saw CODERABBIT_VERSION)"
}

test_skips_the_login_prompt() {
  publish_installer

  run_installer
  assertEquals 'CR_CLI_SKIP_LOGIN' 1 "$(installer_saw CR_CLI_SKIP_LOGIN)"
}

# The installer appends a PATH export to a shell profile, which chezmoi
# manages, whenever its directory is missing from PATH.
test_gives_the_installer_its_directory_on_path() {
  publish_installer

  run_installer
  case ":$(installer_saw PATH):" in
  *":$SANDBOX/.local/bin:"*) ;;
  *) fail "installer PATH lacks $SANDBOX/.local/bin: $(installer_saw PATH)" ;;
  esac
}

# The installer offers a skills setup only while its stdout is a terminal.
test_sends_the_installer_output_to_stderr() {
  publish_installer

  run_installer
  assertEquals 'stdout' '' "$(cat "$STDOUT")"
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
