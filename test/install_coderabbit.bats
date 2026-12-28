#!/usr/bin/env bats
#
# Tests for the Linux and macOS CodeRabbit CLI installer (home/.chezmoitemplates/
# install-coderabbit.sh, run by each OS's run_onchange_after_10-coderabbit-install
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

bats_load_library bats-support
bats_load_library bats-assert

ROOT="$BATS_TEST_DIRNAME/.."
RENDERED="$BATS_FILE_TMPDIR/coderabbit-install.sh"
SANDBOX="$BATS_TEST_TMPDIR"
BIN="$SANDBOX/bin"
RELEASE="$SANDBOX/release"
CURL_LOG="$SANDBOX/curl.log"
INSTALLER_ENV="$SANDBOX/installer.env"
STDOUT="$SANDBOX/stdout"

# Rendering is the slow part, and every test runs the same output.
setup_file() {
  command -v chezmoi >/dev/null 2>&1 || skip 'chezmoi not available'
  chezmoi execute-template --source "$ROOT/home" --no-tty \
    <"$ROOT/home/.chezmoiscripts/linux/run_onchange_after_10-coderabbit-install.sh.tmpl" \
    >"$RENDERED"
  VERSION=$(chezmoi execute-template --source "$ROOT/home" --no-tty \
    '{{ .coderabbit_version }}')
  export VERSION
}

# Stubs curl and publishes an install.sh that records the CODERABBIT_ and CR_
# variables, the PATH, and the kind of stdout it ran with, and prints to stdout as the real one
# does.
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
if [ -p /dev/fd/1 ]; then stdout=pipe; else stdout=other; fi
{
  env | grep -E '^(CODERABBIT|CR)_' | sort
  echo "PATH=$PATH"
  echo "STDOUT=$stdout"
} >"$INSTALLER_ENV"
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
  sed -n "s/^$1=//p" "$INSTALLER_ENV"
}

@test "fetches the installer from the pinned release" {
  make_sandbox
  run_installer

  run head -n 1 "$CURL_LOG"
  assert_output "https://cli.coderabbit.ai/releases/$VERSION/install.sh"
}

@test "runs the installer" {
  make_sandbox
  run_installer

  assert [ -s "$INSTALLER_ENV" ]
}

@test "asks for the pinned version" {
  make_sandbox
  run_installer

  run installer_saw CODERABBIT_VERSION
  assert_output "$VERSION"
}

@test "skips the login prompt" {
  make_sandbox
  run_installer

  run installer_saw CR_CLI_SKIP_LOGIN
  assert_output 1
}

# The installer appends a PATH export to a shell profile, which chezmoi
# manages, whenever its directory is missing from PATH.
@test "gives the installer its directory on PATH" {
  make_sandbox
  run_installer

  run installer_saw PATH
  assert_output --regexp "(^|:)$SANDBOX/\.local/bin(:|$)"
}

@test "sends the installer output to stderr" {
  make_sandbox
  run_installer

  run cat "$STDOUT"
  assert_output ''
}

# The installer offers a skills setup whenever its stdout is a terminal.
# bats runs without one, so a plain redirect to stderr passes here yet points
# stdout at the terminal during a real apply; only a pipe stays non-terminal
# under both.
@test "gives the installer a piped stdout" {
  make_sandbox
  run_installer

  run installer_saw STDOUT
  assert_output pipe
}
