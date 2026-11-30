#!/usr/bin/env bash
# Sets the Debian VM of Android's Terminal app up to run Docker for Termux and
# to mount Termux's home over sshfs. `avf provision` runs it in the VM as the
# default user, and again whenever it changes, so every step must be safe to
# repeat.

set -euo pipefail

sudo apt-get update
# Recommends would bring needrestart, which stops an interactive apt run to
# ask which services to restart, along with criu and git, which nothing here
# uses. docker-cli is among them, since Debian's docker.io only recommends its
# client, and so is named here with the CA store the daemon pulls through.
sudo apt-get install -y --no-install-recommends \
  ca-certificates docker-buildx docker-cli docker-compose docker.io sshfs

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
sudo mkdir -p /etc/systemd/system/containerd.service.d
printf '%s\n' 'version = 2' 'disabled_plugins = ["io.containerd.grpc.v1.cri"]' |
  sudo tee /etc/containerd/avf.toml >/dev/null
printf '%s\n' '[Service]' 'ExecStart=' \
  'ExecStart=/usr/bin/containerd --config /etc/containerd/avf.toml' |
  sudo tee /etc/systemd/system/containerd.service.d/avf.conf >/dev/null
sudo systemctl daemon-reload
sudo systemctl restart containerd

# Group membership applies from the next login, and every ssh connection is
# one.
sudo usermod -aG docker "$(id -un)"
