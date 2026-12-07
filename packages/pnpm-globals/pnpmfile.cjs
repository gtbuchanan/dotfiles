/* The pnpmfile `pnpm add -g` loads, through the --config.global-pnpmfile in
 * home/.chezmoitemplates/pnpm-globals. pnpm accepts only a .cjs or .mjs
 * pnpmfile, so this requires the TypeScript modules, whose types Node strips.
 */
const { patches } = require('./src/patches.ts');
const { createReadPackage } = require('./src/read-package.ts');

module.exports = { hooks: { readPackage: createReadPackage(patches) } };
