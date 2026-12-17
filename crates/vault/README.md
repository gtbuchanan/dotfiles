# vault

Resolves a service's address and token from a Bitwarden vault item and keeps the pair in a cache sealed to the platform's credential store. The `vault` binary diagnoses that resolution without printing the token; the library is what the credential wrappers and the other vault readers (`bw`, `sops-age-key`, `ssh-agent-seed`, `ssh-askpass`) build on. Termux seals the cache under the Android hardware keystore and Windows under DPAPI. Linux and macOS have no store yet, so there every cache read misses and every write fails with that reason. See [`docs/bitwarden.md`](https://github.com/gtbuchanan/dotfiles/blob/main/docs/bitwarden.md) for the rules every reader follows, and [`docs/home-assistant.md`](https://github.com/gtbuchanan/dotfiles/blob/main/docs/home-assistant.md) for the `hass` profile in use.

## Usage

```text
vault <profile> check|status|refresh|reset [--instance <id>]
```

Profiles are `hass` (Home Assistant) and `grafana`. No command prints the token: wrappers that need the value resolve it in their own process.

| Command   | Does                                                                                        |
| --------- | ------------------------------------------------------------------------------------------- |
| `check`   | Resolves the credential and reports its shape, such as the token length                     |
| `status`  | Reports each cache's remaining time from its expiry alone, touching neither store nor vault |
| `refresh` | Drops the profile's caches and resolves again                                               |
| `reset`   | Removes every cache and the store's key                                                     |

Exit codes: 0 on success, 1 on a failure, 2 on a bad invocation.

## Profiles and the vault items they search

A profile names a search term, the custom field holding the token, and, where the service has several instances, the field that tells them apart.

| Profile   | Default search   | Token field  | Instance field | Search override      |
| --------- | ---------------- | ------------ | -------------- | -------------------- |
| `grafana` | `Grafana`        | `Loki Token` | none           | `GRAFANA_VAULT_ITEM` |
| `hass`    | `Home Assistant` | `CLI Token`  | `CLI ID`       | `HASS_VAULT_ITEM`    |

The address is the item's first login URI. Selection works as follows.

- `bw` matches names and URIs loosely, so the search is only a prefilter. The result narrows to items whose token field is non-blank.
- An item set that still fits more than once is refused rather than guessed, because the candidates are equally valid answers.
- A URI that is not `https://` is refused: a long-lived token over cleartext is worth failing over.
- Every search runs `bw sync` first, since the CLI serves a local copy that refreshes on nothing else. A failed sync still searches the local copy.

## Instances of one service

`HASS_VAULT_INSTANCE` or `--instance` picks among several `hass` items, defaulting to `home`; `--instance` wins. Items are matched on `CLI ID`, not on name, because every instance matches the same loose search and an item's name is prose that gets edited. Field values are compared trimmed and case-folded. Naming an id no item carries fails and lists the ids that exist. `grafana` has one item and rejects `--instance`.

`check` names the instance it resolved. `status` reports the current instance first, then every other instance with a cache file; which instances exist is vault knowledge it cannot reach without a lookup, so only ones that have resolved at least once appear:

```text
home (current): cached credentials valid for 604780s
parents: cached credentials valid for 604790s
```

The id also names the cache file, so it is lowercased and limited to letters, digits, dot, underscore and dash, starting with a letter or digit. That keeps it from leaving the profile's directory or landing on a dotfile.

## Cache layout and seal binding

State lives under `$XDG_STATE_HOME/vault` (default `~/.local/state/vault`), one directory per profile and one file per instance. On Unix only the owner can enter that directory; on Windows it keeps the ACL it inherits, and DPAPI is what keeps the key from another account. Each profile has its own key, so `reset` on one leaves the others intact.

The cache is AES-256-GCM under a key-encryption key from the platform's store; on Termux that key is derived from a signature made inside the keystore. The seal binds the expiry, the profile, its search term, the instance, and a refresh epoch as associated data:

- Editing the expiry breaks decryption instead of extending the window.
- Pointing `HASS_VAULT_ITEM` at another item, or renaming a cache file between instances, fails closed rather than serving another item's credential.
- The cache is read before the vault is touched, so without the binding a stale or wrong credential would be served silently for the rest of the window.

The idle window slides: a read past its halfway mark seals the value again. A lapse costs a vault lookup, not a failure. The session that unlocks the vault comes from the `bw` wrapper's `session key`, so a cold resolve may raise its fingerprint prompt.

`termux-keystore` reports a missing alias by printing nothing and exiting 0. A signer that does not check would fold that to the SHA-256 of nothing and use that public constant as its key, round-tripping perfectly while bound to nothing. The key is created before any write, and an empty signature is refused. The test suite asserts the binding directly, because no assertion about behavior can detect it.

## Sealing the cache on Windows

DPAPI protects data for the signed-in user rather than holding a key, so the key the cache is sealed under is 32 random bytes kept in `kek.dpapi` in the profile's directory, protected with the profile's alias as the entropy.

A key file that will not unprotect stays in place, and every write fails until `reset` removes it. An unprotect can fail and later succeed, as while the user's master key is not loaded, and replacing the key on one failure would orphan every cache sealed under it. Two processes creating the first key at once settle on one: the file is created only while absent, and the process that loses takes the winner's key.

DPAPI unseals for any process running as the user, with no presence check like the keystore's fingerprint. It protects a copied file, another account and offline disk access, and nothing against code already running as you. The idle window is therefore what bounds exposure, so Windows keeps it at four hours where Termux keeps a week.

Windows has no `bw` wrapper yet, so the session comes from `bw-session-windows.ps1`, which raises a Windows Hello prompt through the Bitwarden desktop app on a cold cache.

## Refreshing after a token rotation

`refresh` bumps a profile-wide epoch that every seal binds, then removes all of the profile's caches, so every instance costs one vault round trip afterward. A resolve already in flight when the bump lands writes a cache no later read opens, and says so on stderr. `reset` bumps the epoch before it removes anything, so a resolve in flight across it can't seal the credential it cleared under the key that replaces the old one.

Run it after changing the token in the vault. Resolution never reaches `bw` while a valid cache holds, so the old token keeps being served until its window lapses, and the service answers 401. `check` still succeeds in that state, because it verifies that credentials resolve, not that the service accepts them.

## Testing

The DPAPI store's tests run against the real DPAPI in a temporary directory, on Windows only. Every other test drives the library against a fake store and stub `bw` and session programs recorded in a sandbox, so none reaches the real keystore or vault.
