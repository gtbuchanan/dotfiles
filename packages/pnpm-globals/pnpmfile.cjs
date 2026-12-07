/* The pnpmfile `pnpm add -g` loads, through the --config.global-pnpmfile in
 * home/.chezmoitemplates/pnpm-globals. pnpm accepts only a .cjs or .mjs
 * pnpmfile, so this loads the TypeScript source, whose types Node strips.
 */
module.exports = require('./src/pnpmfile.cts');
