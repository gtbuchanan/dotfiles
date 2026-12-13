#!/usr/bin/env bash
# Sets the Debian VM of Android's Terminal app up to run Docker for Termux and
# to mount Termux's home over sshfs. `avf provision` runs it in the VM as the
# default user, every time, so each step checks the VM before it changes
# anything.

set -euo pipefail

# Recommends would bring needrestart, which stops an interactive apt run to
# ask which services to restart, along with criu and git, which nothing here
# uses. docker-cli is among them, since Debian's docker.io only recommends its
# client, and so is named here with the CA store the daemon pulls through.
packages=(ca-certificates docker-buildx docker-cli docker-compose docker.io sshfs)
# A removed package keeps a dpkg entry, so only `ii`, installed, counts.
installed=$(dpkg-query -W -f '${db:Status-Abbrev}\n' "${packages[@]}" 2>/dev/null |
  grep -c '^ii ' || true)
if [ "$installed" -ne "${#packages[@]}" ]; then
  sudo apt-get update
  sudo apt-get install -y --no-install-recommends "${packages[@]}"
fi

# FUSE refuses every user but the one who mounted, root included, without
# allow_other, and the Docker daemon that bind-mounts Termux's home runs as
# root. Mounts opt in with -o allow_other; this only permits them to.
sudo grep -qx user_allow_other /etc/fuse.conf ||
  printf 'user_allow_other\n' | sudo tee -a /etc/fuse.conf >/dev/null

# Docker reaches containerd over its socket and never uses the CRI plugin, the
# interface Kubernetes drives. That plugin listens on a random localhost port,
# a new one every start, and the Terminal app asks to forward each one it sees.
# The config is a file of our own rather than an edit to the packaged one, which
# would turn the next upgrade of containerd into a conffile prompt.
# Restarting containerd stops every running container, so it happens only
# when a file changed.
changed=false
write_config() { # $1 = path, $2 = content
  if [ "$(sudo cat "$1" 2>/dev/null)" != "$2" ]; then
    printf '%s\n' "$2" | sudo tee "$1" >/dev/null
    changed=true
  fi
}
sudo mkdir -p /etc/systemd/system/containerd.service.d
write_config /etc/containerd/avf.toml \
  "$(printf '%s\n' 'version = 2' 'disabled_plugins = ["io.containerd.grpc.v1.cri"]')"
write_config /etc/systemd/system/containerd.service.d/avf.conf \
  "$(printf '%s\n' '[Service]' 'ExecStart=' \
    'ExecStart=/usr/bin/containerd --config /etc/containerd/avf.toml')"
if [ "$changed" = true ]; then
  sudo systemctl daemon-reload
  sudo systemctl restart containerd
fi

# Group membership applies from the next login, and every ssh connection is
# one.
sudo usermod -aG docker "$(id -un)"
