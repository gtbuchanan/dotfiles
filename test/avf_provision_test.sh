#!/usr/bin/env bash
#
# Tests for the VM's provisioning script (home/dot_local/lib/avf-provision.sh),
# which `avf provision` runs in the Debian VM of Android's Terminal app.
#
# Each test runs the script in a sandbox standing in for the VM. Inside it,
# `sudo` is a stub that records each privileged call instead of running it,
# except `tee`, `grep` and `cat`, which it runs with every /etc path moved
# under the sandbox's root/, so the files the script writes can be read back.
# `dpkg-query` reports installed only the packages $STUB_INSTALLED names.
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2): each behavior is a `test_*`
# function, discovered and summarized by the framework. Deliberately no `set -e`
# -- errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly ROOT="$PWD"
readonly SCRIPT="$ROOT/home/dot_local/lib/avf-provision.sh"

# --- harness ----------------------------------------------------------------

# Builds a sandbox and prints its path. It holds:
#   vmbin/sudo        appends its argv to sudo.log; runs `tee`, `grep` and
#                     `cat` with every /etc path moved under root/, and only
#                     logs the rest, exiting $STUB_SUDO_EXIT
#   vmbin/dpkg-query  prints `ii ` for each package in $STUB_INSTALLED and
#                     fails on any other, as dpkg-query does on one unknown
#   vmhome/           the VM user's home
make_sandbox() {
  local sandbox
  sandbox=$(mktemp -d)
  mkdir -p "$sandbox/vmbin" "$sandbox/vmhome"

  cat >"$sandbox/vmbin/sudo" <<STUB
#!$(command -v sh)
printf '%s\n' "\$*" >>"$sandbox/sudo.log"
case "\$1" in tee | grep | cat) ;; *) exit "\${STUB_SUDO_EXIT:-0}" ;; esac
cmd=\$1
shift
for arg; do
  shift
  case "\$arg" in
    /etc/*) arg=$sandbox/root\$arg && mkdir -p "\${arg%/*}" ;;
  esac
  set -- "\$@" "\$arg"
done
exec "\$cmd" "\$@"
STUB

  cat >"$sandbox/vmbin/dpkg-query" <<'STUB'
#!/bin/sh
status=0
while [ "$#" -gt 0 ]; do
  case "$1" in
    -f) shift 2 && continue ;;
    -*) shift && continue ;;
  esac
  package=$1
  shift
  case " $STUB_INSTALLED " in
    *" $package "*) printf 'ii \n' ;;
    *)
      echo "dpkg-query: no packages found matching $package" >&2
      status=1
      ;;
  esac
done
exit "$status"
STUB

  chmod +x "$sandbox/vmbin/sudo" "$sandbox/vmbin/dpkg-query"
  printf '%s\n' "$sandbox"
}

provision() {
  HOME="$SANDBOX/vmhome" PATH="$SANDBOX/vmbin:$PATH" bash "$SCRIPT" >/dev/null 2>&1
}

setUp() {
  SANDBOX=$(make_sandbox)
}

tearDown() {
  rm -rf "$SANDBOX"
}

# Prints each word of every `apt-get install` call after the subcommand, one
# per line: its options and its packages.
install_args() {
  sed -n 's/^apt-get install //p' "$SANDBOX/sudo.log" 2>/dev/null | tr ' ' '\n'
}

installs() { # $1 = package
  install_args | grep -qxF -e "$1"
}

# Line number of the first sudo call matching $1, or nothing.
sudo_line() {
  grep -nxF "$1" "$SANDBOX/sudo.log" 2>/dev/null | head -n 1 | cut -d: -f1
}

# Debian's fuse3 ships the option commented out.
stage_fuse_conf() {
  mkdir -p "$SANDBOX/root/etc"
  printf '#mount_max = 1000\n#user_allow_other\n' >"$SANDBOX/root/etc/fuse.conf"
}

# --- tests ------------------------------------------------------------------

test_installs_docker() {
  provision

  assertTrue 'docker.io not installed' 'installs docker.io'
}

# Debian's docker.io only recommends its CLI.
test_installs_the_docker_cli() {
  provision

  assertTrue 'docker-cli not installed' 'installs docker-cli'
}

# The Docker daemon verifies registries against the system's CA store.
test_installs_ca_certificates() {
  provision

  assertTrue 'ca-certificates not installed' 'installs ca-certificates'
}

test_leaves_out_recommended_packages() {
  provision

  assertTrue 'recommends installed' 'installs --no-install-recommends'
}

test_installs_docker_compose() {
  provision

  assertTrue 'docker-compose not installed' 'installs docker-compose'
}

test_installs_docker_buildx() {
  provision

  assertTrue 'docker-buildx not installed' 'installs docker-buildx'
}

test_installs_sshfs() {
  provision

  assertTrue 'sshfs not installed' 'installs sshfs'
}

readonly PACKAGES='ca-certificates docker-buildx docker-cli docker-compose docker.io sshfs'

test_skips_apt_when_every_package_is_installed() {
  STUB_INSTALLED=$PACKAGES provision

  assertNotContains "$(cat "$SANDBOX/sudo.log" 2>/dev/null)" 'apt-get'
}

test_installs_when_one_package_is_missing() {
  STUB_INSTALLED=${PACKAGES% sshfs} provision

  assertTrue 'sshfs not installed' 'installs sshfs'
}

test_lets_fuse_mounts_allow_other_users() {
  stage_fuse_conf

  provision

  assertEquals 1 "$(grep -cx user_allow_other "$SANDBOX/root/etc/fuse.conf")"
}

test_allows_other_users_once_when_rerun() {
  stage_fuse_conf
  provision

  provision

  assertEquals 1 "$(grep -cx user_allow_other "$SANDBOX/root/etc/fuse.conf")"
}

test_adds_the_user_to_the_docker_group() {
  provision

  assertContains "$(cat "$SANDBOX/sudo.log" 2>/dev/null)" \
    "usermod -aG docker $(id -un)"
}

test_disables_the_cri_plugin_of_containerd() {
  provision

  assertContains "$(cat "$SANDBOX/root/etc/containerd/avf.toml" 2>/dev/null)" \
    'disabled_plugins = ["io.containerd.grpc.v1.cri"]'
}

test_starts_containerd_with_its_own_config() {
  provision

  assertContains \
    "$(cat "$SANDBOX/root/etc/systemd/system/containerd.service.d/avf.conf" 2>/dev/null)" \
    'ExecStart=/usr/bin/containerd --config /etc/containerd/avf.toml'
}

test_restarts_containerd_on_its_reloaded_unit() {
  provision

  local reload restart
  reload=$(sudo_line 'systemctl daemon-reload')
  restart=$(sudo_line 'systemctl restart containerd')
  assertTrue "reload at '$reload', restart at '$restart'" \
    "[ -n '$reload' ] && [ -n '$restart' ] && [ '$reload' -lt '$restart' ]"
}

test_leaves_containerd_running_when_its_config_is_unchanged() {
  provision
  rm "$SANDBOX/sudo.log"

  provision

  assertNotContains "$(cat "$SANDBOX/sudo.log" 2>/dev/null)" 'restart containerd'
}

test_restarts_containerd_when_its_config_changed() {
  provision
  printf 'version = 2\n' >"$SANDBOX/root/etc/containerd/avf.toml"
  rm "$SANDBOX/sudo.log"

  provision

  assertContains "$(cat "$SANDBOX/sudo.log" 2>/dev/null)" 'restart containerd'
}

test_fails_when_a_step_fails() {
  STUB_SUDO_EXIT=1 provision
  assertNotEquals 0 "$?"
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
