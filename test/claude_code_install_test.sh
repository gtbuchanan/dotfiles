#!/usr/bin/env bash
#
# Tests for the Termux Claude Code installer
# (home/.chezmoiscripts/android/run_onchange_after_claude-code-install.sh.tmpl),
# which installs the claude-code-termux launcher at the release pinned in
# home/.chezmoidata/claude-code.yaml.
#
# The script verifies no checksum: it relies on that release being immutable,
# so the pinned tag cannot move and its assets cannot be replaced. What is
# asserted is that it checks that property before installing anything.
#
# Rendered with `chezmoi execute-template`, which consults no .chezmoiignore,
# so the suite runs on any host with chezmoi even though the script deploys
# only on Termux.
#
# Nothing real is reached. A `curl` stub serves each URL's last segment from a
# fixture directory and logs the URL: `v<version>` is the release API's JSON,
# beside the .deb and install.sh. The fixture install.sh records that it ran;
# `dpkg-query` reports the launcher absent and `claude-code-termux-update` is
# a no-op.
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2): each behavior is a `test_*`
# function, discovered and summarized by the framework. Deliberately no `set -e`
# -- errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly ROOT="$PWD"
readonly SOURCE="$ROOT/home/.chezmoiscripts/android/run_onchange_after_claude-code-install.sh.tmpl"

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
    '{{ .claude_code_termux_version }}')
}

oneTimeTearDown() {
  [ -n "${RENDERED:-}" ] && rm -f "$RENDERED"
}

setUp() {
  SANDBOX=$(mktemp -d)
  BIN="$SANDBOX/bin"
  RELEASE="$SANDBOX/release"
  CURL_LOG="$SANDBOX/curl.log"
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
echo "$url" >>"$CURL_LOG"
src="$RELEASE_DIR/${url##*/}"
[ -f "$src" ] || exit 22
if [ -n "$out" ]; then cp "$src" "$out"; else cat "$src"; fi
STUB

  # The script names its temporary .deb with GNU mktemp's --suffix, which
  # Termux has and BSD mktemp (the macOS leg) lacks; this applies the suffix
  # itself on top of whichever mktemp the host provides.
  cat >"$BIN/mktemp" <<STUB
#!/usr/bin/env bash
suffix='' args=()
for arg in "\$@"; do
  case "\$arg" in
    --suffix=*) suffix=\${arg#--suffix=} ;;
    *) args+=("\$arg") ;;
  esac
done
file=\$("$(command -v mktemp)" "\${args[@]}") || exit 1
mv "\$file" "\$file\$suffix" && printf '%s\n' "\$file\$suffix"
STUB

  printf '#!/usr/bin/env bash\nexit 0\n' >"$BIN/dpkg-query"
  printf '#!/usr/bin/env bash\nexit 0\n' >"$BIN/claude-code-termux-update"
  chmod +x "$BIN/"*

  printf 'deb\n' >"$RELEASE/claude-code-termux_${VERSION}_aarch64.deb"
  printf 'touch "%s/installed"\n' "$SANDBOX" >"$RELEASE/install.sh"
}

tearDown() {
  [ -n "${SANDBOX:-}" ] && rm -rf "$SANDBOX"
}

# Publishes the release API's answer for the pinned tag, with `immutable` set
# to $1.
publish_release() {
  printf '{"tag_name":"v%s","immutable":%s}\n' "$VERSION" "$1" \
    >"$RELEASE/v$VERSION"
}

run_installer() {
  HOME="$SANDBOX" \
    PATH="$BIN:$PATH" \
    CURL_LOG="$CURL_LOG" \
    RELEASE_DIR="$RELEASE" \
    CHEZMOI_WORKING_TREE="$ROOT" \
    bash "$RENDERED" >/dev/null 2>&1
}

installer_ran() { [ -e "$SANDBOX/installed" ]; }

# --- behavior ---------------------------------------------------------------

test_installs_an_immutable_release() {
  publish_release true

  run_installer
  assertTrue 'installer ran' installer_ran
}

test_fails_on_a_mutable_release() {
  publish_release false

  run_installer
  assertNotEquals 'exit status' 0 $?
}

test_does_not_run_the_installer_from_a_mutable_release() {
  publish_release false

  run_installer
  assertFalse 'installer ran' installer_ran
}

# A bare name in a raw URL resolves to a branch as readily as a tag, and only
# the tag is what the immutable release locks.
test_fetches_the_installer_by_its_tag_ref() {
  publish_release true

  run_installer
  assertContains 'installer URL' "$(cat "$CURL_LOG")" \
    "/refs/tags/v$VERSION/install.sh"
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
