# shellcheck shell=bash
# Hardware-bound, biometric-gated session cache for the Bitwarden CLI, sourced
# by the bw wrapper (~/.local/bin/wrappers/bw), which serves it as `bw session`
# and draws on it for every bw call that needs the vault.
#
# The caller defines die() and BW, the path of the real bw, before sourcing
# this. A sourced file rather than part of the wrapper so the wrapper's tests
# can stand a stub in for the keystore and fingerprint dialogs.
#
# Termux-only -- the at-rest wrapping is bound to the Android hardware
# keystore, so other platforms would need their own implementation against
# Keychain/Secure Enclave or DPAPI rather than a port of this.
#
# The Bitwarden CLI deliberately never persists the symmetric key that decrypts
# vault items -- it hands it back from `bw unlock` and expects the caller to
# carry it in BW_SESSION. Caching that key in a plain file would leave the vault
# effectively unlocked for anyone who can read the filesystem, including an
# offline copy of /data pulled via adb or root.
#
# This wraps the session key at rest instead:
#
#   - The key-encryption key (KEK) is derived from an RSA signature produced
#     inside the Android hardware keystore. PKCS#1 v1.5 signing is
#     deterministic, so signing a fixed context string yields a stable value,
#     and the private key is non-extractable -- so the cache is inert on any
#     machine but this device.
#   - Every read is gated behind a fingerprint prompt, so a cached session is
#     not silently usable by someone holding the unlocked phone.
#   - The cache carries an authenticated idle expiry. `bw` itself has no vault
#     timeout, so this supplies one: past the window the vault is locked for
#     real and the master password is required again. The expiry is bound as
#     GCM additional authenticated data, so editing it in the cache file makes
#     decryption fail rather than extending the window.
#
# The cache is persistent rather than living in TMPDIR, which Termux wipes on
# app start. That is a deliberate trade: the biometric path then applies across
# restarts -- roughly what Bitwarden desktop's biometric unlock does -- at the
# cost of a wrapped session key that outlives the app and is usable by anything
# running as this user. Off-device it stays inert either way.
#
# The idle window is correspondingly long. Lapsing destroys the session key, so
# a short window would mean the master password nearly every time and the
# fingerprint gate would almost never engage.
#
# Both prompts -- fingerprint and master password -- are native Android dialogs
# rather than TTY input, matching pinentry-termux and ssh-askpass-termux. They
# reach the user even when stdin is a pipe, as it is when git drives `ssha`, and
# autofill can target a real field where it cannot against a terminal.

# Stable identifiers, deliberately independent of any filename: changing the
# alias or the context string orphans the existing hardware key and makes every
# already-cached session undecryptable. They predate the move into the wrapper,
# which is why they still say bw-session.
readonly KEY_ALIAS=bw-session-kek
readonly KEK_CONTEXT='bw-session-kek/v1'
readonly CACHE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/bw-session"
readonly CACHE="$CACHE_DIR/session.enc"

# Sliding idle window, in seconds. Each successful read pushes the expiry out
# again. Override with BW_SESSION_IDLE_TIMEOUT.
readonly IDLE_TIMEOUT="${BW_SESSION_IDLE_TIMEOUT:-2592000}"

# Fails unless the tools the cache needs are installed. Called before any cache
# command rather than on load, so a bw call that never touches the vault does
# not need them.
require_session_tools() {
  command -v jq >/dev/null || die 'jq not found'
  local tool
  for tool in termux-dialog termux-keystore; do
    command -v "$tool" >/dev/null ||
      die "$tool not found (pkg install termux-api)"
  done
}

# Master password via a native dialog, the same way pinentry-termux and
# ssh-askpass-termux surface theirs. No terminal is involved, so this works when
# git drives `ssha` with the ssh transport on stdin, and Android
# password-manager autofill can target a real field as it cannot against TTY
# input. Empty means the dialog was cancelled.
prompt_master_password() {
  local result
  result=$(termux-dialog text -p -t 'Bitwarden' \
    -i 'Master password' 2>/dev/null || true)
  jq -r '.text // empty' <<<"$result" 2>/dev/null || true
}

# SHA-256 of the empty string. termux-keystore reports a failed sign by writing
# nothing and exiting 0, so an unchecked sign folds to this public constant --
# on write and read alike, so a session sealed under it round-trips while bound
# to nothing, and opens off-device.
readonly EMPTY_SIGNATURE_KEK=e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855

# Derives the KEK as hex, creating the hardware key on first use, or fails.
#
# No -u validity window is set: the fingerprint gate below already supplies
# per-use consent, and -u expires relative to the last *device* unlock, which
# would force a master-password re-entry in the middle of any long session that
# never cycles the lock screen. Set BW_SESSION_KEY_VALIDITY to opt in.
derive_kek() {
  if ! termux-keystore list 2>/dev/null | jq -e --arg a "$KEY_ALIAS" \
    'map(select(.alias == $a)) | length > 0' >/dev/null; then
    local -a opts=(-a RSA -s 2048)
    [[ -n "${BW_SESSION_KEY_VALIDITY:-}" ]] &&
      opts+=(-u "$BW_SESSION_KEY_VALIDITY")
    termux-keystore generate "$KEY_ALIAS" "${opts[@]}" >/dev/null ||
      die 'could not create hardware key'
  fi

  local kek
  kek=$(printf '%s' "$KEK_CONTEXT" |
    termux-keystore sign "$KEY_ALIAS" SHA256withRSA |
    sha256sum | cut -d' ' -f1)
  [[ -n "$kek" && "$kek" != "$EMPTY_SIGNATURE_KEK" ]] ||
    die 'could not sign with the hardware key'
  printf '%s' "$kek"
}

# Requires a fingerprint touch. Fails closed -- set BW_SESSION_NO_BIOMETRIC=1
# on a device with no enrolled fingerprint.
require_fingerprint() {
  [[ -n "${BW_SESSION_NO_BIOMETRIC:-}" ]] && return 0
  command -v termux-fingerprint >/dev/null ||
    die 'termux-fingerprint not found (pkg install termux-api)'

  local result auth
  result=$(termux-fingerprint -t 'Bitwarden' \
    -d 'Authenticate to use the cached vault session' 2>/dev/null || true)
  auth=$(jq -r '.auth_result // empty' <<<"$result" 2>/dev/null || true)

  if [[ "$auth" != AUTH_RESULT_SUCCESS ]]; then
    printf '%s\n' "$result" >&2
    die 'fingerprint authentication failed'
  fi
}

# The KEK travels to node via the environment rather than argv, which would be
# visible in any process listing.
encrypt_session() {
  local kek=$1 exp=$2
  BW_KEK="$kek" BW_EXP="$exp" node -e '
    const crypto = require("crypto");
    const kek = Buffer.from(process.env.BW_KEK, "hex");
    const exp = process.env.BW_EXP;
    const iv = crypto.randomBytes(12);
    const cipher = crypto.createCipheriv("aes-256-gcm", kek, iv);
    cipher.setAAD(Buffer.from(exp));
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

decrypt_session() {
  local kek=$1
  BW_KEK="$kek" node -e '
    const crypto = require("crypto");
    const kek = Buffer.from(process.env.BW_KEK, "hex");
    const o = JSON.parse(require("fs").readFileSync(0, "utf8"));
    const d = crypto.createDecipheriv("aes-256-gcm", kek,
      Buffer.from(o.iv, "base64"));
    d.setAAD(Buffer.from(String(o.exp)));
    d.setAuthTag(Buffer.from(o.tag, "base64"));
    process.stdout.write(Buffer.concat([
      d.update(Buffer.from(o.ct, "base64")),
      d.final(),
    ]).toString());
  '
}

store_session() {
  local key=$1 kek=$2
  local exp=$(($(date +%s) + IDLE_TIMEOUT))
  local tmp
  mkdir -p "$CACHE_DIR"
  chmod 700 "$CACHE_DIR"
  tmp=$(mktemp "${CACHE}.XXXXXX")
  chmod 600 "$tmp"
  printf '%s' "$key" | encrypt_session "$kek" "$exp" >"$tmp"
  mv "$tmp" "$CACHE"
}

discard_cache() {
  rm -f "$CACHE"
}

# The password reaches bw through the environment, scoped to the single command
# so it is never exported script-wide; argv would expose it in any process
# listing.
fresh_unlock() {
  local kek=$1 key pw
  pw=$(prompt_master_password)
  [[ -n "$pw" ]] || die 'unlock cancelled'
  key=$(BW_PASSWORD="$pw" "$BW" unlock --passwordenv BW_PASSWORD --raw) ||
    die 'unlock failed'
  store_session "$key" "$kek"
  printf '%s' "$key"
}

# Prints the session key.
cmd_get() {
  require_session_tools
  local kek
  kek=$(derive_kek) || exit 1

  if [[ ! -s "$CACHE" ]]; then
    fresh_unlock "$kek"
    return
  fi

  # Checked before decrypting to avoid a pointless fingerprint prompt on an
  # already-dead session; the value is authenticated during decryption.
  local exp
  exp=$(jq -r '.exp // 0' "$CACHE" 2>/dev/null || echo 0)
  if [[ "$(date +%s)" -ge "$exp" ]]; then
    "$BW" lock >/dev/null 2>&1 || true
    discard_cache
    printf 'bw: idle timeout reached, vault locked\n' >&2
    fresh_unlock "$kek"
    return
  fi

  require_fingerprint

  local key
  if ! key=$(decrypt_session "$kek" <"$CACHE" 2>/dev/null) ||
    [[ -z "$key" ]]; then
    discard_cache
    printf 'bw: cache unreadable, re-unlocking\n' >&2
    fresh_unlock "$kek"
    return
  fi

  # Slide the idle window forward on each use.
  store_session "$key" "$kek"
  printf '%s' "$key"
}

cmd_check() {
  local key
  key=$(cmd_get)
  BW_SESSION="$key" "$BW" unlock --check >/dev/null 2>&1 ||
    die 'session key is not valid'
  printf 'session valid\n'
}

cmd_lock() {
  "$BW" lock >/dev/null 2>&1 || true
  discard_cache
  printf 'vault locked\n'
}

# Drops the hardware key too, making any surviving cache permanently undecryptable.
cmd_reset() {
  require_session_tools
  cmd_lock
  termux-keystore delete "$KEY_ALIAS" 2>/dev/null || true
  printf 'hardware key removed\n'
}

cmd_status() {
  require_session_tools
  printf 'vault:     %s\n' "$("$BW" status 2>/dev/null | jq -r '.status // "unknown"')"
  printf 'key alias: %s\n' \
    "$(termux-keystore list 2>/dev/null |
      jq -r --arg a "$KEY_ALIAS" \
        'if map(select(.alias == $a)) | length > 0 then "present" else "absent" end')"

  if [[ -s "$CACHE" ]]; then
    local remaining=$(($(jq -r '.exp // 0' "$CACHE") - $(date +%s)))
    if [[ "$remaining" -gt 0 ]]; then
      printf 'cache:     valid, expires in %ds\n' "$remaining"
    else
      printf 'cache:     expired\n'
    fi
  else
    printf 'cache:     empty\n'
  fi
}
