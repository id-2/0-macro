import { checkCompatibility } from '@rox-one/extension-sdk';
import { describe, expect, it } from 'vitest';
import { EXTENSION_MANIFESTS } from './manifests.generated';

describe('bundled packages on a host with document providers', () => {
  it('every bundled release is compatible with this host', () => {
    expect(EXTENSION_MANIFESTS.length).toBeGreaterThan(50);
    for (const manifest of EXTENSION_MANIFESTS) {
      expect({
        id: `${manifest.id}@${manifest.version}`,
        problems: checkCompatibility(manifest.compatibility),
      }).toEqual({ id: `${manifest.id}@${manifest.version}`, problems: [] });
    }
  });

  it('no file type is declared by two packages, nor the synced note type md', () => {
    const owners = new Map<string, string>();
    for (const manifest of EXTENSION_MANIFESTS) {
      for (const contribution of manifest.contributions ?? []) {
        if (contribution.kind !== 'documentProvider') continue;
        for (const { fileType } of contribution.formats) {
          // Notes are stored by the sync service, not as a file a provider
          // could read and write.
          expect(fileType, manifest.id).not.toBe('md');
          const owner = owners.get(fileType);
          if (owner !== undefined)
            expect(owner, `${fileType} in ${manifest.id}`).toBe(manifest.id);
          owners.set(fileType, manifest.id);
        }
      }
    }
    expect(owners.get('oddeck')).toBe('rox.open-design');
    expect(owners.get('markdown')).toBe('rox.markdown');
  });
});
