#!/usr/bin/env bats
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

bats_load_library bats-support
bats_load_library bats-assert

ROOT="$BATS_TEST_DIRNAME/.."
RENDERED="$BATS_FILE_TMPDIR/claude-code-install.sh"
SANDBOX="$BATS_TEST_TMPDIR"
BIN="$SANDBOX/bin"
RELEASE="$SANDBOX/release"
CURL_LOG="$SANDBOX/curl.log"

# Rendering is the slow part, and every test runs the same output.
setup_file() {
  command -v chezmoi >/dev/null 2>&1 || skip 'chezmoi not available'
  chezmoi execute-template --source "$ROOT/home" --no-tty \
    <"$ROOT/home/.chezmoiscripts/android/run_onchange_after_claude-code-install.sh.tmpl" \
    >"$RENDERED"
  VERSION=$(chezmoi execute-template --source "$ROOT/home" --no-tty \
    '{{ .claude_code_termux_version }}')
  export VERSION
}

# Stubs the commands the installer runs and publishes the release's .deb and
# install.sh, which records that it ran.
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

@test "installs an immutable release" {
  make_sandbox
  publish_release true

  run_installer
  assert [ -e "$SANDBOX/installed" ]
}

@test "fails on a mutable release" {
  make_sandbox
  publish_release false

  run run_installer
  assert_failure
}

@test "does not run the installer from a mutable release" {
  make_sandbox
  publish_release false

  run run_installer
  refute [ -e "$SANDBOX/installed" ]
}

# A bare name in a raw URL resolves to a branch as readily as a tag, and only
# the tag is what the immutable release locks.
@test "fetches the installer by its tag ref" {
  make_sandbox
  publish_release true

  run_installer
  run cat "$CURL_LOG"
  assert_output --partial "/refs/tags/v$VERSION/install.sh"
}
