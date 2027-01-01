# A Termux device as it stands before its first `chezmoi apply`: the bare
# Termux userland, chezmoi and git from pkg, and the source tree at the commit
# the build was given. The apply's own before-script installs everything else
# from pkg, as it does on a device. The apply itself is the container's
# command, so the image caches everything before it. See docs/first-apply.md.
#
# The tag names the architecture, which the task picks to match the daemon.
ARG TAG=aarch64
FROM termux/termux-docker:${TAG}
# The task finds the images it built by this label, to prune the ones a
# rebuild leaves untagged.
LABEL dotfiles.first-apply=android

# As the system user, which every Termux process runs as on a device. Started
# as root, the image's entrypoint drops to it through `su … env -i`, which
# discards the environment set here. termux-exec, which a device arms in its
# shell profile, and libc++_shared, which some prebuilt binaries need beside
# bionic, load first in every process, as gtb termux runs them.
USER system
# Commands that can't work in a container get a stub in a directory ahead of
# $PREFIX/bin, as --init stands in for Android's init.
ENV HOME=/data/data/com.termux/files/home \
  PREFIX=/data/data/com.termux/files/usr \
  PATH=/data/data/com.termux/files/android-stubs:/data/data/com.termux/files/usr/bin \
  TMPDIR=/data/data/com.termux/files/usr/tmp \
  LD_PRELOAD=/data/data/com.termux/files/usr/lib/libc++_shared.so:/data/data/com.termux/files/usr/lib/libtermux-exec.so
WORKDIR /data/data/com.termux/files/home

# - termux-reload-settings, which dscar-font runs after relinking the font,
#   signals the Termux app through Android's `am`, which has no framework to
#   reach here. It does nothing.
# - `gpgconf --kill` never returns in termux-docker, even with only gnupg
#   installed, and apt-key runs `gpgconf --kill all` after each signature
#   check, so it would hang every `apt-get update`. A new container has no
#   agent to kill, so the stub returns at once for --kill and hands anything
#   else to the real gpgconf.
COPY --chown=system:system <<'STUB' ../android-stubs/termux-reload-settings
#!/data/data/com.termux/files/usr/bin/sh
STUB
COPY --chown=system:system <<'STUB' ../android-stubs/gpgconf
#!/data/data/com.termux/files/usr/bin/sh
case " $* " in
*" --kill "*) exit 0 ;;
esac
exec /data/data/com.termux/files/usr/bin/gpgconf "$@"
STUB
RUN chmod +x ../android-stubs/termux-reload-settings ../android-stubs/gpgconf

# What a new device needs before its first apply: its packages upgraded, as
# Termux has a device do first, then chezmoi, from pkg as a device takes it
# rather than at the repo's pin, and git to clone with. The image's own
# packages lag the repository, and a new package can need a newer library
# than they hold: git and openssh fail to load libcrypto without it. The
# upgrade takes a package's new config files, since nothing can answer the
# prompt for one.
#
# pkg otherwise picks a mirror at random on every run, and one caught
# mid-sync serves an index of the wrong size, which apt drops, failing the
# build for a reason unrelated to the commit. Linking chosen_mirrors pins
# Termux's default, Cloudflare's cache of packages.termux.dev, as
# termux-change-repo does.
RUN ln -s "$PREFIX/etc/termux/mirrors/default" "$PREFIX/etc/termux/chosen_mirrors" \
  && pkg update -y \
  && apt-get -y -o Dpkg::Options::=--force-confnew full-upgrade \
  && pkg install -y chezmoi git

# The host type the apply renders for, which the task passes. chezmoi keys a
# prompt's answer by its text, not by the data key it fills.
# lintSkipExternals skips every external: the dev repos clone over SSH, and
# the container has no key.
ARG HOSTTYPE=personal
COPY --chown=system:system . .local/share/chezmoi
RUN git -C .local/share/chezmoi init -q \
  && git -C .local/share/chezmoi add -A \
  && git -C .local/share/chezmoi -c user.name=me -c user.email=me@localhost commit -qm source \
  && chezmoi init --no-tty \
    --promptChoice "What type of host are you on=$HOSTTYPE" \
    --override-data '{"lintSkipExternals":true}'

CMD ["chezmoi", "apply", "--no-tty", "--override-data", "{\"lintSkipExternals\":true}"]
