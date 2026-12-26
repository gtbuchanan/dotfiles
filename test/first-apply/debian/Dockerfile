# A Debian host as it stands before its first `chezmoi apply`: the packages a
# new machine has, a user with sudo, chezmoi, and the source tree at the commit
# the build was given. The apply itself is the container's command, so the
# image caches everything before it. See docs/first-apply.md.
FROM debian:trixie
# The task finds the images it built by this label, to prune the ones a
# rebuild leaves untagged.
LABEL dotfiles.first-apply=debian

# What a desktop install already has and the apply assumes: node needs
# libatomic, pwsh needs ICU, and avf's tests read `ps`. The C toolchain the
# Rust crates link with is left to the apply's 20-packages, which installs it
# before the build.
RUN apt-get update \
  && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    ca-certificates curl git libatomic1 libicu76 procps sudo \
  && rm -rf /var/lib/apt/lists/*

# chezmoi where a package manager puts it, as the README's snap and Homebrew
# installs do: on the default PATH, outside ~/.local/bin, which the first
# apply starts without.
# The repo's own pin in .config/mise.toml, which the task passes, so a run's
# result follows the commit rather than the day the base layers were cached.
ARG CHEZMOI_VERSION
RUN sh -c "$(curl -fsLS get.chezmoi.io)" -- -b /usr/local/bin -t "v$CHEZMOI_VERSION"

RUN useradd --create-home --shell /bin/bash me \
  && echo 'me ALL=(ALL) NOPASSWD:ALL' >/etc/sudoers.d/me
USER me
WORKDIR /home/me

# The host type the apply renders for, which the task passes. chezmoi keys a
# prompt's answer by its text, not by the data key it fills.
# lintSkipExternals skips every external: the dev repos clone over SSH, and
# the container has no key.
ARG HOSTTYPE=personal
COPY --chown=me:me . .local/share/chezmoi
RUN git -C .local/share/chezmoi init -q \
  && git -C .local/share/chezmoi add -A \
  && git -C .local/share/chezmoi -c user.name=me -c user.email=me@localhost commit -qm source \
  && chezmoi init --no-tty \
    --promptChoice "What type of host are you on=$HOSTTYPE" \
    --override-data '{"lintSkipExternals":true}'

CMD ["chezmoi", "apply", "--no-tty", "--override-data", "{\"lintSkipExternals\":true}"]
