#!/usr/bin/env bats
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

bats_load_library bats-support
bats_load_library bats-assert

ROOT="$BATS_TEST_DIRNAME/.."
RENDERED="$BATS_FILE_TMPDIR/install-mise.sh"
SANDBOX="$BATS_TEST_TMPDIR"
BIN="$SANDBOX/bin"
RELEASE="$SANDBOX/release"
CURL_LOG="$SANDBOX/curl.log"
INSTALLER_ENV="$SANDBOX/installer.env"

# Rendering is the slow part, and every test runs the same output.
setup_file() {
  command -v chezmoi >/dev/null 2>&1 || skip 'chezmoi not available'
  chezmoi execute-template --source "$ROOT/home" --no-tty \
    <"$ROOT/home/.chezmoiscripts/linux/run_onchange_before_00-install-mise.sh.tmpl" \
    >"$RENDERED"
  VERSION=$(chezmoi execute-template --source "$ROOT/home" --no-tty \
    '{{ .mise_version }}')
  export VERSION
}

# Stubs curl and publishes an install.sh that records the MISE_ variables it
# ran with.
make_sandbox() {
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
  sed -n "s/^$1=//p" "$INSTALLER_ENV"
}

@test "fetches the installer from the pinned release" {
  make_sandbox
  run_installer

  run head -n 1 "$CURL_LOG"
  assert_output "https://github.com/jdx/mise/releases/download/v$VERSION/install.sh"
}

@test "runs the installer" {
  make_sandbox
  run_installer

  assert [ -s "$INSTALLER_ENV" ]
}

@test "asks for the pinned version" {
  make_sandbox
  run_installer

  run installer_saw MISE_VERSION
  assert_output "$VERSION"
}

@test "installs into the local bin" {
  make_sandbox
  run_installer

  run installer_saw MISE_INSTALL_PATH
  assert_output "$SANDBOX/.local/bin/mise"
}

@test "skips a matching install" {
  make_sandbox
  run_installer

  run installer_saw MISE_INSTALL_SKIP_IF_EXISTS
  assert_output 1
}

@test "downloads only from GitHub" {
  make_sandbox
  run_installer

  run installer_saw MISE_INSTALL_FROM_GITHUB
  assert_output 1
}
