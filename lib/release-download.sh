# shellcheck shell=bash
# Downloads release assets for the chezmoi install scripts: look up a published
# checksum, fetch and verify an asset, refuse a release that is not immutable,
# and prune the versions a newer pin replaced.
#
# The scripts source this from the working tree at run time --
#   . "${CHEZMOI_WORKING_TREE:?}/lib/release-download.sh"
# -- rather than including a template partial. Rendered into each script, its
# text would join every caller's run_onchange hash, so any edit here would
# re-run every installer; read at run time it stays a plain file that hk lints
# and the test suite exercises directly. Reading the path from the environment
# keeps it out of the hash as well (see AGENTS.md). It is not deployed: `before`
# scripts source it too, before anything under ~/.local exists.
#
# macOS runs the shared Nerd Font and ble.sh installers with its /bin/bash, so
# this stays within bash 3.2: no case-modifying expansions, no namerefs.
#
# Each function prints its own diagnostic and returns non-zero, so a caller
# under `set -e` stops on failure with the reason already said.

# Prints the lowercase SHA-256 the sums file on stdin publishes for asset $1.
#
# Covers the formats releases publish: `<hash>  <name>`, sha256sum's binary
# mode `<hash> *<name>`, a `./` path prefix, and PowerShell's UTF-16LE file
# with a byte-order mark and CRLF endings. Deleting NULs, CRs and the mark's
# two bytes, none of which an ASCII sums file contains, reduces that to the
# first form. The name must match whole, so an asset whose name extends this
# one (a -musl build beside the glibc one) cannot stand in for it.
release_sums_lookup() { # $1 = asset name
  local digest
  digest=$(LC_ALL=C tr -d '\000\r\377\376' | LC_ALL=C awk -v name="$1" '
    {
      hash = $1
      file = $2
      sub(/^\*/, "", file)
      sub(/^\.\//, "", file)
    }
    file == name { print tolower(hash); exit }
  ')
  if [ -z "$digest" ]; then
    printf 'release-download: no checksum published for %s\n' "$1" >&2
    return 1
  fi
  printf '%s\n' "$digest"
}

# Downloads $1 to $2 if its SHA-256 is $3, leaving $2 untouched otherwise.
#
# Staged in a directory beside the destination, so the last step is a rename
# within one filesystem: anything reading $2 mid-install sees the old file or
# the new one, never a partial write. curl creates the staged file, so it takes
# the mode the umask gives, as a direct download would; a mode in $4 is applied
# before the rename, so a binary never sits at $2 without its execute bit.
release_fetch_verified() { # $1 = url, $2 = destination, $3 = sha256, $4 = mode
  local url=$1 dest=$2 expected=$3 mode=${4:-} staging actual
  mkdir -p "$(dirname "$dest")"
  staging=$(mktemp -d "$dest.XXXXXX")

  if ! curl -fsSL "$url" -o "$staging/asset"; then
    rm -rf "$staging"
    printf 'release-download: could not download %s\n' "$url" >&2
    return 1
  fi

  actual=$(sha256sum "$staging/asset" | cut -d' ' -f1)
  if [ "$actual" != "$expected" ]; then
    rm -rf "$staging"
    printf 'release-download: checksum mismatch for %s: expected %s, got %s\n' \
      "$url" "$expected" "$actual" >&2
    return 1
  fi

  [ -z "$mode" ] || chmod "$mode" "$staging/asset"
  mv -f "$staging/asset" "$dest"
  rmdir "$staging"
}

# Fails unless GitHub reports release $2 of $1 as immutable.
#
# For an asset with no checksum to verify, an immutable release is what makes
# pinning the version pin the bytes: its tag cannot move and its assets cannot
# be replaced. Immutability is per release, so a bump onto one published
# without it would lose that silently; this refuses it instead.
release_require_immutable() { # $1 = owner/repo, $2 = tag
  local immutable
  immutable=$(curl -fsSL "https://api.github.com/repos/$1/releases/tags/$2" |
    jq -r '.immutable') || immutable=''
  if [ "$immutable" != true ]; then
    printf 'release-download: %s %s is not an immutable release; refusing to install\n' \
      "$1" "$2" >&2
    return 1
  fi
}

# Removes every entry of directory $1 matching glob $2 except the one named $3:
# the versions a new pin replaced, files or directories alike. Entries outside
# the glob, such as a stable symlink to the current version, are left alone.
release_prune() { # $1 = directory, $2 = glob, $3 = entry to keep
  local entry
  for entry in "$1"/$2; do
    [ -e "$entry" ] || [ -L "$entry" ] || continue
    [ "${entry##*/}" != "$3" ] || continue
    rm -rf "$entry"
  done
}
