import type { PackageManifest } from '@pnpm/types';

/**
 * Pins one dependency onto one package. `when` says whether it applies to a
 * dependency the manifest already declares ('declared', to repoint it) or
 * omits ('missing', to add it).
 */
export interface Patch {
  readonly dependency: string;
  readonly package: string;
  readonly spec: string;
  readonly when: 'declared' | 'missing';
}

/**
 * Builds pnpm's `readPackage` hook from a list of patches. The hook applies
 * the first patch matching the manifest's name and dependency state, and
 * returns any other manifest unchanged.
 */
export const createReadPackage =
  (patches: readonly Patch[]) =>
    (pkg: PackageManifest): PackageManifest => {
      const patch = patches.find(
        candidate =>
          candidate.package === pkg.name &&
          (candidate.when === 'declared') ===
          Object.hasOwn(pkg.dependencies ?? {}, candidate.dependency),
      );
      return patch
        ? {
            ...pkg,
            dependencies: { ...pkg.dependencies, [patch.dependency]: patch.spec },
          }
        : pkg;
    };
