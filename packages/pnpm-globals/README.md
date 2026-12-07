# pnpm-globals

The JavaScript side of installing the global pnpm packages: today, the
pnpmfile every `pnpm add -g` loads. See
[`docs/pnpm-globals.md`](../../docs/pnpm-globals.md) for the catalog, the
shared template and which script installs each global.

## Global pnpmfile patches

[`pnpmfile.cjs`](pnpmfile.cjs) holds a `readPackage` hook with these patches:

- `volar-service-emmet@0.0.64`'s GitHub-resolved `@emmetio/css-parser`
  dep is repointed to the npm-published version (pnpm 11 rejects the
  fork). Pulled by `@vue/language-server`, installed by
  `install-pnpm-globals`.
- `ink-link` omits its `react` dependency, crashing `tweakcc` under
  pnpm's isolated `node_modules`; the hook adds it. Pulled by `tweakcc`,
  installed by `claude-configure`.
- `@bitwarden/cli` requires the `buffer` shim from its webpack bundle
  without declaring it, crashing `bw` at startup; the hook adds it.
  Latent until pnpm 11 started symlinking global packages into the store
  link farm, which puts the hoisted copy out of node's resolution walk.
  Installed by `install-pnpm-globals` (`personal` only).

The template wires this file via `--config.global-pnpmfile=` on every
`pnpm add -g`, so a global that needs a patch is covered without opting in
per script; the hook is a no-op for packages that match neither name.

## Global pnpmfile name and entry

It applies to global installs only. Keep it out of the workspace root as
`.pnpmfile.cjs`: pnpm auto-discovers that name there and records a
`pnpmfileChecksum` in `pnpm-lock.yaml`, while Renovate regenerates lockfiles
with `--ignore-pnpmfile` and omits the key, so CI's `pnpm install
--frozen-lockfile` would reject every lockfile-touching Renovate PR with
`ERR_PNPM_LOCKFILE_CONFIG_MISMATCH`.

pnpm accepts only a `.cjs` or `.mjs` pnpmfile, so `pnpmfile.cjs` only wires
together TypeScript modules, whose types Node strips:
[`src/read-package.ts`](src/read-package.ts) builds the hook from a patch list,
and [`src/patches.ts`](src/patches.ts) holds the list, its comments carrying
each patch's full mechanism and upstream-issue trail.
