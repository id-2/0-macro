import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { HOST_MANIFEST_FIELDS } from '../src/lib/extension-host/core/types';
import {
  collectReleases,
  HOST_FIELDS,
  PANEL_ICON_FILES,
  renderEntries,
  renderManifests,
  renderRailIcons,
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
  internalNote: 'package only',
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
    expect(renderManifests(releases)).not.toContain('internalNote');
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
    expect(renderRailIcons([])).toContain('> = {};');
  });

  const withPanels = (contributions: unknown[]) => ({ ...CURRENT, contributions });

  it('maps rail panel icons only, each to its own icon file', () => {
    const releases = collectReleases(
      tree(
        {
          '/e/rox.demo/rox-extension.json': withPanels([
            { kind: 'panel', id: 'a', placement: 'rail', icon: 'terminal' },
            { kind: 'panel', id: 'b', placement: 'split', icon: 'brain' },
            { kind: 'objectAction', id: 'c', icon: 'folder-tree' },
          ]),
          '/e/rox.demo/index.ts': true,
        },
        { '/e': ['rox.demo'] }
      ),
      '/e'
    );
    const icons = renderRailIcons(releases);
    expect(icons).toContain("import terminalIcon from '@icon/system/regular/terminal.svg';");
    expect(icons).toContain('  terminal: terminalIcon,');
    expect(icons).not.toContain('brain');
    expect(icons).not.toContain('tree-structure');
  });

  it('rejects an icon name the map does not know', () => {
    expect(() =>
      collectReleases(
        tree(
          {
            '/e/rox.demo/rox-extension.json': withPanels([
              { kind: 'panel', id: 'a', placement: 'split', icon: 'no-such-icon' },
            ]),
            '/e/rox.demo/index.ts': true,
          },
          { '/e': ['rox.demo'] }
        ),
        '/e'
      )
    ).toThrow(/unknown icon "no-such-icon"/);
  });

  it('knows exactly the icon names the manifest validator accepts, each with a file', () => {
    const validate = readFileSync(
      new URL('../../../crates/extensions/extension_manifest/src/validate.rs', import.meta.url),
      'utf8'
    );
    const block = validate.split('// icon-names:start')[1]?.split('// icon-names:end')[0] ?? '';
    const rustNames = [...block.matchAll(/"([a-z0-9-]+)"/g)].map((m) => m[1]);
    expect(rustNames.length).toBeGreaterThan(0);
    expect(Object.keys(PANEL_ICON_FILES).sort()).toEqual(rustNames);
    for (const file of Object.values(PANEL_ICON_FILES)) {
      const path = new URL(`../src/components/icon/system/regular/${file}.svg`, import.meta.url);
      expect(existsSync(path), file).toBe(true);
    }
  });
});
