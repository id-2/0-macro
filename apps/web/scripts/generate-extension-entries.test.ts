import { describe, expect, it } from 'vitest';
import { HOST_MANIFEST_FIELDS } from '../src/lib/extension-host/core/types';
import {
  collectReleases,
  HOST_FIELDS,
  renderEntries,
  renderManifests,
  type SourceTree,
} from './generate-extension-entries';

function tree(files: Record<string, unknown>, dirs: Record<string, string[]>): SourceTree {
  return {
    readJson: (path) => files[path],
    exists: (path) => path in files,
    listDirs: (path) => dirs[path] ?? [],
  };
}

const CURRENT = {
  manifestVersion: '0.1',
  id: 'rox.demo',
  version: '1.1.0',
  license: 'MIT',
  limits: { callsPerMinute: 60 },
};
const PREVIOUS = { ...CURRENT, version: '1.0.0' };

describe('generate-extension-entries', () => {
  it('emits one literal import per bundled release, current first', () => {
    const releases = collectReleases(
      tree(
        {
          '/e/rox.demo/rox-extension.json': CURRENT,
          '/e/rox.demo/index.ts': true,
          '/e/rox.demo/previous/rox-extension.json': PREVIOUS,
          '/e/rox.demo/previous/index.ts': true,
        },
        { '/e': ['rox.demo'], '/e/rox.demo': ['previous'] }
      ),
      '/e'
    );
    const entries = renderEntries(releases);
    expect(releases.map((r) => `${r.version}:${r.slot}`)).toEqual(['1.1.0:current', '1.0.0:previous']);
    expect(entries).toContain("load: () => import('@app/extensions/rox.demo'),");
    expect(entries).toContain("load: () => import('@app/extensions/rox.demo/previous'),");
    // Only host fields reach the startup data.
    expect(renderManifests(releases)).not.toContain('callsPerMinute');
    expect(renderManifests(releases)).toContain('"license": "MIT"');
  });

  it('rejects a manifest whose id differs from its directory', () => {
    expect(() =>
      collectReleases(
        tree(
          { '/e/rox.demo/rox-extension.json': { ...CURRENT, id: 'rox.other' }, '/e/rox.demo/index.ts': true },
          { '/e': ['rox.demo'] }
        ),
        '/e'
      )
    ).toThrow(/directory name/);
  });

  it('rejects a third release and a repeated previous version', () => {
    const files = {
      '/e/rox.demo/rox-extension.json': CURRENT,
      '/e/rox.demo/index.ts': true,
      '/e/rox.demo/old/rox-extension.json': PREVIOUS,
    };
    expect(() =>
      collectReleases(tree(files, { '/e': ['rox.demo'], '/e/rox.demo': ['old'] }), '/e')
    ).toThrow(/at most 2 releases/);
    expect(() =>
      collectReleases(
        tree(
          {
            '/e/rox.demo/rox-extension.json': CURRENT,
            '/e/rox.demo/index.ts': true,
            '/e/rox.demo/previous/rox-extension.json': CURRENT,
            '/e/rox.demo/previous/index.ts': true,
          },
          { '/e': ['rox.demo'], '/e/rox.demo': ['previous'] }
        ),
        '/e'
      )
    ).toThrow(/repeats version/);
  });

  it('copies exactly the fields HostManifest keeps', () => {
    expect([...HOST_FIELDS]).toEqual([...HOST_MANIFEST_FIELDS]);
  });

  it('an empty tree gives empty tables', () => {
    expect(renderEntries([])).toContain('EXTENSION_ENTRIES: readonly ExtensionEntry[] = [];');
  });
});
