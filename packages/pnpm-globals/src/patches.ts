import type { Patch } from './read-package.ts';

/* Dependency fixups for globals whose published manifests don't survive
 * pnpm's isolated node_modules. Adding a case is a new entry here, never a
 * new branch in the hook.
 */
export const patches: readonly Patch[] = [
  /* @bitwarden/cli's webpack bundle requires the `buffer` shim (note the
   * trailing slash in `require("buffer/")` — not the node builtin) without
   * declaring it; npm's hoisted layout supplies it, so upstream never notices.
   *
   * Latent for us until pnpm 11 started symlinking global packages into the
   * store link farm (`store/v11/links/...`). Node resolves to realpath before
   * walking node_modules, so the search now starts inside the store and never
   * reaches the global dir's hoisted `.pnpm/node_modules`, where buffer sits.
   * `bw` then dies at startup with "Cannot find module 'buffer/'".
   *
   * Only Buffer.from(...).toString(...) is used — identical in buffer 5 and 6.
   * No upstream issue is filed. Drop this patch once the CLI declares buffer.
   */
  {
    package: '@bitwarden/cli',
    dependency: 'buffer',
    spec: '^6',
    when: 'missing',
  },
  /* Patch volar-service-emmet@0.0.64's git-resolved @emmetio/css-parser to the
   * npm-published version. pnpm 11's blockExoticSubdeps rejects the github
   * fork, and overrides/packageExtensions aren't honored in the global config.
   *
   * The fix shipped in volar-service-emmet 0.0.67+, but @vue/language-server
   * 2.x pins 0.0.64 exactly with no v2 backport tracked upstream
   * (https://github.com/volarjs/services/issues/112). We're stuck on v2
   * because v3 requires the LSP client to forward tsserver/request messages to
   * vtsls, which Claude Code doesn't implement
   * (https://github.com/Piebald-AI/claude-code-lsps/issues/43).
   */
  {
    package: 'volar-service-emmet',
    dependency: '@emmetio/css-parser',
    spec: '^0.4.1',
    when: 'declared',
  },
];
