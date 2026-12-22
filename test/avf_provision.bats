#!/usr/bin/env bats
#
# Tests for the VM's provisioning script (home/dot_local/lib/avf-provision.sh),
# which `avf provision` runs in the Debian VM of Android's Terminal app.
#
# Each test runs the script in a sandbox standing in for the VM. Inside it,
# `sudo` is a stub that records each privileged call instead of running it,
# except `tee`, `grep` and `cat`, which it runs with every /etc path moved
# under the sandbox's root/, so the files the script writes can be read back.
# `dpkg-query` reports installed only the packages $STUB_INSTALLED names.

bats_load_library bats-support
bats_load_library bats-assert

SCRIPT="$BATS_TEST_DIRNAME/../home/dot_local/lib/avf-provision.sh"
SANDBOX="$BATS_TEST_TMPDIR"
PACKAGES='ca-certificates docker-buildx docker-cli docker-compose docker.io sshfs'

# Builds the sandbox. It holds:
#   vmbin/sudo        appends its argv to sudo.log; runs `tee`, `grep` and
#                     `cat` with every /etc path moved under root/, and only
#                     logs the rest, exiting $STUB_SUDO_EXIT
#   vmbin/dpkg-query  prints `ii ` for each package in $STUB_INSTALLED and
#                     fails on any other, as dpkg-query does on one unknown
#   vmhome/           the VM user's home
make_sandbox() {
  mkdir -p "$SANDBOX/vmbin" "$SANDBOX/vmhome"

  cat >"$SANDBOX/vmbin/sudo" <<STUB
#!$(command -v sh)
printf '%s\n' "\$*" >>"$SANDBOX/sudo.log"
case "\$1" in tee | grep | cat) ;; *) exit "\${STUB_SUDO_EXIT:-0}" ;; esac
cmd=\$1
shift
for arg; do
  shift
  case "\$arg" in
    /etc/*) arg=$SANDBOX/root\$arg && mkdir -p "\${arg%/*}" ;;
  esac
  set -- "\$@" "\$arg"
done
exec "\$cmd" "\$@"
STUB

  cat >"$SANDBOX/vmbin/dpkg-query" <<'STUB'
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

  chmod +x "$SANDBOX/vmbin/sudo" "$SANDBOX/vmbin/dpkg-query"
}

provision() {
  HOME="$SANDBOX/vmhome" PATH="$SANDBOX/vmbin:$PATH" bash "$SCRIPT" >/dev/null 2>&1
}

# Prints each word of every `apt-get install` call after the subcommand, one
# per line: its options and its packages.
install_args() {
  sed -n 's/^apt-get install //p' "$SANDBOX/sudo.log" | tr ' ' '\n'
}

# Line number of the first sudo call matching $1, or nothing.
sudo_line() {
  grep -nxF "$1" "$SANDBOX/sudo.log" | head -n 1 | cut -d: -f1
}

# Debian's fuse3 ships the option commented out.
stage_fuse_conf() {
  mkdir -p "$SANDBOX/root/etc"
  printf '#mount_max = 1000\n#user_allow_other\n' >"$SANDBOX/root/etc/fuse.conf"
}

@test "installs docker" {
  make_sandbox
  provision

  run install_args
  assert_line docker.io
}

# Debian's docker.io only recommends its CLI.
@test "installs the docker CLI" {
  make_sandbox
  provision

  run install_args
  assert_line docker-cli
}

# The Docker daemon verifies registries against the system's CA store.
@test "installs ca-certificates" {
  make_sandbox
  provision

  run install_args
  assert_line ca-certificates
}

@test "leaves out recommended packages" {
  make_sandbox
  provision

  run install_args
  assert_line --no-install-recommends
}

@test "installs docker-compose" {
  make_sandbox
  provision

  run install_args
  assert_line docker-compose
}

@test "installs docker-buildx" {
  make_sandbox
  provision

  run install_args
  assert_line docker-buildx
}

@test "installs sshfs" {
  make_sandbox
  provision

  run install_args
  assert_line sshfs
}

@test "skips apt when every package is installed" {
  make_sandbox
  STUB_INSTALLED=$PACKAGES provision

  run cat "$SANDBOX/sudo.log"
  refute_output --partial 'apt-get'
}

@test "installs when one package is missing" {
  make_sandbox
  STUB_INSTALLED=${PACKAGES% sshfs} provision

  run install_args
  assert_line sshfs
}

@test "lets FUSE mounts allow other users" {
  make_sandbox
  stage_fuse_conf

  provision

  run grep -cx user_allow_other "$SANDBOX/root/etc/fuse.conf"
  assert_output 1
}

@test "allows other users once when rerun" {
  make_sandbox
  stage_fuse_conf
  provision

  provision

  run grep -cx user_allow_other "$SANDBOX/root/etc/fuse.conf"
  assert_output 1
}

@test "adds the user to the docker group" {
  make_sandbox
  provision

  run cat "$SANDBOX/sudo.log"
  assert_line "usermod -aG docker $(id -un)"
}

@test "disables the CRI plugin of containerd" {
  make_sandbox
  provision

  run cat "$SANDBOX/root/etc/containerd/avf.toml"
  assert_output --partial 'disabled_plugins = ["io.containerd.grpc.v1.cri"]'
}

@test "starts containerd with its own config" {
  make_sandbox
  provision

  run cat "$SANDBOX/root/etc/systemd/system/containerd.service.d/avf.conf"
  assert_output --partial 'ExecStart=/usr/bin/containerd --config /etc/containerd/avf.toml'
}

@test "restarts containerd on its reloaded unit" {
  make_sandbox
  provision

  local reload restart
  reload=$(sudo_line 'systemctl daemon-reload')
  restart=$(sudo_line 'systemctl restart containerd')
  assert [ -n "$reload" ]
  assert [ -n "$restart" ]
  assert [ "$reload" -lt "$restart" ]
}

@test "leaves containerd running when its config is unchanged" {
  make_sandbox
  provision
  rm "$SANDBOX/sudo.log"

  provision

  run cat "$SANDBOX/sudo.log"
  refute_output --partial 'restart containerd'
}

@test "restarts containerd when its config changed" {
  make_sandbox
  provision
  printf 'version = 2\n' >"$SANDBOX/root/etc/containerd/avf.toml"
  rm "$SANDBOX/sudo.log"

  provision

  run cat "$SANDBOX/sudo.log"
  assert_output --partial 'restart containerd'
}

@test "fails when a step fails" {
  make_sandbox
  STUB_SUDO_EXIT=1 run provision

  assert_failure
}
