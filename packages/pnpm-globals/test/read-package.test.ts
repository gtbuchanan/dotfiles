import type { PackageManifest } from '@pnpm/types';
import { describe, it } from 'vitest';
import { type Patch, createReadPackage } from '../src/read-package.ts';

const addsMissing: Patch = {
  dependency: 'shim',
  package: 'broken',
  spec: '^2',
  when: 'missing',
};

const repointsDeclared: Patch = {
  dependency: 'forked',
  package: 'pinned',
  spec: '^3',
  when: 'declared',
};

const readPackage = createReadPackage([addsMissing, repointsDeclared]);

const manifest = (
  name: string,
  dependencies: Readonly<Record<string, string>>,
): PackageManifest => ({ dependencies, name, version: '1.0.0' });

describe.concurrent(createReadPackage, () => {
  it('adds a dependency a missing patch names', ({ expect }) => {
    const result = readPackage(manifest('broken', {}));

    expect(result.dependencies).toStrictEqual({ shim: '^2' });
  });

  it('leaves a missing patch unapplied once the manifest declares the dependency', ({ expect }) => {
    const result = readPackage(manifest('broken', { shim: '^1' }));

    expect(result.dependencies).toStrictEqual({ shim: '^1' });
  });

  it('adds a missing dependency to a manifest with no dependencies field', ({ expect }) => {
    const result = readPackage({ name: 'broken', version: '1.0.0' });

    expect(result.dependencies).toStrictEqual({ shim: '^2' });
  });

  it('repoints a dependency a declared patch names', ({ expect }) => {
    const result = readPackage(manifest('pinned', { forked: 'github:someone/forked' }));

    expect(result.dependencies).toStrictEqual({ forked: '^3' });
  });

  it('leaves a declared patch unapplied when the manifest omits the dependency', ({ expect }) => {
    const result = readPackage(manifest('pinned', {}));

    expect(result.dependencies).toStrictEqual({});
  });

  it('keeps the manifest\'s other dependencies when it patches one', ({ expect }) => {
    const result = readPackage(manifest('broken', { other: '1.0.0' }));

    expect(result.dependencies).toStrictEqual({ other: '1.0.0', shim: '^2' });
  });

  it('passes a package no patch names through unchanged', ({ expect }) => {
    const unrelated = manifest('unrelated', {});

    expect(readPackage(unrelated)).toStrictEqual(unrelated);
  });
});
