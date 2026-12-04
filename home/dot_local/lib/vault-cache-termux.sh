# shellcheck shell=bash
# A credential cache sealed to the Android hardware keystore, sourced by the
# Termux vault readers that keep what they resolved between runs.
#
# The scheme is the bw session cache's (see bw-session-termux.sh for the full
# rationale): a KEK from a deterministic signature by a non-extractable key,
# AES-256-GCM, the expiry bound as AAD so editing it breaks decryption rather
# than extending the window. The cache is therefore inert off-device.
#
# A sourced file rather than a chezmoi template partial so each reader stays a
# plain file that hk can lint, as with bw-vault-termux.sh. The caller defines
# two functions, then calls vault_cache_init before anything else here:
#
#   die()          prints its argument to stderr and exits non-zero
#   cache_aad()    given the epoch, prints a JSON array of the strings bound
#                  into the AAD after the expiry; it must include the epoch
#
# Changing the key alias or the context orphans the existing hardware key and
# makes an already-cached credential undecryptable, as does changing what
# cache_aad binds or in what order.

# Fixes where this cache lives and how long it lasts.
#
#   $1  the hardware key's alias; distinct per reader, so resetting one leaves
#       the others' caches intact
#   $2  the string signed to derive the KEK
#   $3  the cache file
#   $4  the generation file `refresh` bumps; see encrypt_cache
#   $5  the sliding idle window, in seconds
vault_cache_init() {
  VAULT_CACHE_KEY_ALIAS=$1
  VAULT_CACHE_CONTEXT=$2
  VAULT_CACHE_FILE=$3
  VAULT_CACHE_EPOCH=$4
  VAULT_CACHE_IDLE_TIMEOUT=$5
  readonly VAULT_CACHE_KEY_ALIAS VAULT_CACHE_CONTEXT VAULT_CACHE_FILE \
    VAULT_CACHE_EPOCH VAULT_CACHE_IDLE_TIMEOUT
}

# Writes $2 to $1 through a private temporary file, so a reader never sees a
# half-written cache and never sees one world-readable.
write_private() {
  local path=$1 content=$2 tmp
  mkdir -p "${path%/*}"
  chmod 700 "${path%/*}"
  tmp=$(mktemp "${path}.XXXXXX")
  chmod 600 "$tmp"
  printf '%s' "$content" >"$tmp"
  mv "$tmp" "$path"
}

# --- hardware key -----------------------------------------------------------

# SHA-256 of the empty string, and why the guard below exists. termux-keystore
# reports a missing alias by writing nothing and raising a Termux:API error
# notification -- then exits 0. So a blind sign does not fail; it folds to this
# constant, which anyone can compute. Unrecognised, it becomes a hardcoded KEK,
# and since the same constant comes out on write and read the cache round-trips
# perfectly while bound to nothing.
readonly EMPTY_SIGNATURE_KEK=e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855

# Signs the context string and folds the signature to a hex key. The signature
# never lands in a variable or a file -- it is the key material, and bash cannot
# hold its NUL bytes regardless.
sign_context() {
  printf '%s' "$VAULT_CACHE_CONTEXT" |
    termux-keystore sign "$VAULT_CACHE_KEY_ALIAS" SHA256withRSA 2>/dev/null |
    sha256sum | cut -d' ' -f1
}

# Derives the KEK as hex, or fails. Deliberately does not create the key --
# ensure_key does, on the write path only. On a read a missing alias is a miss,
# not cause to mint a key the existing cache was never sealed with.
derive_kek() {
  local kek
  kek=$(sign_context) || return 1
  [[ -n "$kek" && "$kek" != "$EMPTY_SIGNATURE_KEK" ]] || return 1
  printf '%s' "$kek"
}

# Creates the hardware key if absent, so everything written is sealed under a
# real one. Probes with `list` rather than letting a sign fail: signing a missing
# alias costs an error notification and reports nothing, exiting 0 either way.
#
# No -u validity window: nothing here gates on presence, and -u expires relative
# to the last device unlock, stranding the cache mid-session.
ensure_key() {
  termux-keystore list 2>/dev/null | jq -e --arg a "$VAULT_CACHE_KEY_ALIAS" \
    'map(select(.alias == $a)) | length > 0' >/dev/null && return

  termux-keystore generate "$VAULT_CACHE_KEY_ALIAS" -a RSA -s 2048 >/dev/null ||
    die 'could not create hardware key'
}

# --- cache ------------------------------------------------------------------

# The KEK travels to node via the environment rather than argv, which would be
# visible in any process listing.
#
# The AAD binds the expiry, so editing it breaks decryption rather than
# extending the window, followed by whatever the caller's cache_aad binds.
#
# The epoch must be among those. It is what makes a `refresh` safe against a
# resolve already in flight. Checking the epoch before writing narrows that race
# but cannot close it: the check and the write are separate steps, so a refresh
# landing between them still gets its cleared cache repopulated with the stale
# value. Sealing under the epoch moves the check to read time, where it is
# inherently atomic -- a cache written under a superseded epoch simply will not
# open, and is treated as the miss it is. No lock, and nothing held across the
# vault call.
#
# NUL-separated so no field can be crafted to collide with another. The fields
# reach node as JSON because bash cannot hold a NUL.
encrypt_cache() {
  local kek=$1 exp=$2 epoch=$3
  VAULT_CACHE_KEK="$kek" VAULT_CACHE_EXP="$exp" \
    VAULT_CACHE_AAD="$(cache_aad "$epoch")" node -e '
    const crypto = require("crypto");
    const kek = Buffer.from(process.env.VAULT_CACHE_KEK, "hex");
    const exp = process.env.VAULT_CACHE_EXP;
    const iv = crypto.randomBytes(12);
    const cipher = crypto.createCipheriv("aes-256-gcm", kek, iv);
    cipher.setAAD(Buffer.from([exp,
      ...JSON.parse(process.env.VAULT_CACHE_AAD)].join("\0")));
    const ct = Buffer.concat([
      cipher.update(require("fs").readFileSync(0)),
      cipher.final(),
    ]);
    process.stdout.write(JSON.stringify({
      v: 1,
      exp: Number(exp),
      iv: iv.toString("base64"),
      tag: cipher.getAuthTag().toString("base64"),
      ct: ct.toString("base64"),
    }));
  '
}

decrypt_cache() {
  local kek=$1 epoch=$2
  VAULT_CACHE_KEK="$kek" VAULT_CACHE_AAD="$(cache_aad "$epoch")" node -e '
    const crypto = require("crypto");
    const kek = Buffer.from(process.env.VAULT_CACHE_KEK, "hex");
    const o = JSON.parse(require("fs").readFileSync(0, "utf8"));
    const d = crypto.createDecipheriv("aes-256-gcm", kek,
      Buffer.from(o.iv, "base64"));
    d.setAAD(Buffer.from([String(o.exp),
      ...JSON.parse(process.env.VAULT_CACHE_AAD)].join("\0")));
    d.setAuthTag(Buffer.from(o.tag, "base64"));
    process.stdout.write(Buffer.concat([
      d.update(Buffer.from(o.ct, "base64")),
      d.final(),
    ]).toString());
  '
}

# The unauthenticated expiry, read without touching the keystore, so a lapsed or
# absent cache is rejected before paying for a round trip. Decryption
# authenticates it properly, so trusting it here only risks work that then fails.
cache_expiry_of() {
  local path=$1
  if [[ -s "$path" ]]; then
    jq -r '.exp // 0' "$path" 2>/dev/null || printf '0'
  else
    printf '0'
  fi
}

cache_expiry() {
  cache_expiry_of "$VAULT_CACHE_FILE"
}

# The epoch check here is a fast path, not the guarantee: it skips a doomed
# keystore round trip and leaves a diagnosable line when a refresh has already
# landed. What actually makes the write safe is sealing under that epoch, which
# a later read will refuse -- see encrypt_cache.
#
# A seal that fails or comes back empty is not written: an empty file would
# replace whatever was cached and turn every later read into a silent miss.
store_credential() {
  local plain=$1 epoch=$2 kek exp sealed

  if [[ "$(read_epoch)" != "$epoch" ]]; then
    printf '%s: a refresh landed mid-resolve; not caching this result\n' \
      "${0##*/}" >&2
    return 0
  fi

  ensure_key
  kek=$(derive_kek) || die 'could not sign with the hardware key'
  exp=$((EPOCHSECONDS + VAULT_CACHE_IDLE_TIMEOUT))
  if ! sealed=$(printf '%s' "$plain" | encrypt_cache "$kek" "$exp" "$epoch") ||
    [[ -z "$sealed" ]]; then
    printf '%s: could not seal the cache; not caching this result\n' \
      "${0##*/}" >&2
    return 0
  fi
  write_private "$VAULT_CACHE_FILE" "$sealed"
}

# This cache only: a reader keeping several (one per instance) loses nothing
# else to a failed read, since dropping the others would cost each an unrelated
# vault round trip.
discard_cache() {
  rm -f "$VAULT_CACHE_FILE"
}

read_epoch() {
  [[ -s "$VAULT_CACHE_EPOCH" ]] && cat "$VAULT_CACHE_EPOCH" || printf ''
}

bump_epoch() {
  write_private "$VAULT_CACHE_EPOCH" "$EPOCHSECONDS-$RANDOM$RANDOM-$$"
}

# Prints the cached value, or fails. A wrong device, a rewritten
# expiry, and a dropped hardware key are indistinguishable here and all equally
# unusable, so each is treated as a miss.
read_cache() {
  local epoch=$1 exp kek plain

  exp=$(cache_expiry)
  if [[ "$EPOCHSECONDS" -ge "$exp" ]]; then
    discard_cache
    return 1
  fi

  kek=$(derive_kek) || {
    discard_cache
    return 1
  }

  if ! plain=$(decrypt_cache "$kek" "$epoch" <"$VAULT_CACHE_FILE" 2>/dev/null) ||
    [[ -z "$plain" ]]; then
    discard_cache
    return 1
  fi

  if [[ $((exp - EPOCHSECONDS)) -lt $((VAULT_CACHE_IDLE_TIMEOUT / 2)) ]]; then
    store_credential "$plain" "$epoch"
  fi

  printf '%s' "$plain"
}
