import { interfaceLanguageReady, setInterfaceLanguage } from '@app/lib/i18n';
import type {
  CatalogItemDto,
  PackageDetailDto,
} from '@queries/extensions/types';
import { afterEach, describe, expect, it } from 'vitest';
import { APP_DEPS, toDetails, toListing } from './source';

function serverCatalogItem(
  packageId: string,
  overrides: Partial<CatalogItemDto> = {}
): CatalogItemDto {
  return {
    packageId,
    nameKey: `${packageId}:name`,
    summaryKey: `${packageId}:summary`,
    publisher: 'rox',
    latestVersion: '0.1.1',
    categories: ['agents'],
    installedVersion: null,
    ...overrides,
  };
}

afterEach(async () => {
  setInterfaceLanguage('en');
  await interfaceLanguageReady(2_000);
});

describe('extensions source localized display resolution', () => {
  it('resolves rox.agent-graph to Russian display text via bundled manifest keys when server sends <id>:name', async () => {
    setInterfaceLanguage('ru');
    await interfaceLanguageReady(5_000);

    const listing = toListing(APP_DEPS, serverCatalogItem('rox.agent-graph'));
    expect(listing.displayName.en).toBe('Граф агентов');
    expect(listing.displayName.en).not.toContain('rox.agent-graph:name');
    expect(listing.task.en).not.toContain('rox.agent-graph:summary');
    expect(listing.task.en.length).toBeGreaterThan(0);
  });

  it('maps package detail permission reasonKey through manifest permissions in Russian', async () => {
    setInterfaceLanguage('ru');
    await interfaceLanguageReady(5_000);

    const detail: PackageDetailDto = {
      item: serverCatalogItem('rox.agent-graph'),
      bundledVersions: ['0.1.1', '0.1.0'],
      parts: [],
      permissions: [
        {
          capability: 'sessions.read',
          scope: 'team',
          reasonKey: 'perm_sessions_read',
          granted: false,
        },
        {
          capability: 'tasks.read',
          scope: 'team',
          reasonKey: 'perm_tasks_read',
          granted: true,
        },
      ],
      dependencies: [],
    };

    const resolved = toDetails(APP_DEPS, {
      detail,
      health: undefined,
      grants: [],
    });
    expect(resolved.listing.displayName.en).toBe('Граф агентов');
    const sessionsPerm = resolved.listing.permissions.find(
      (p) => p.capability === 'sessions.read'
    );
    expect(sessionsPerm).toBeDefined();
    expect(sessionsPerm?.reason.en).not.toContain('extAgentGraph.');
    expect(sessionsPerm?.reason.en).not.toBe('perm_sessions_read');
    expect(sessionsPerm?.reason.en.length).toBeGreaterThan(0);
  });

  it('falls back safely to server keys when a package is not in the bundled manifests', () => {
    setInterfaceLanguage('en');
    const listing = toListing(
      APP_DEPS,
      serverCatalogItem('rox.unknown-future-pkg')
    );
    expect(listing.displayName.en).toBe('rox.unknown-future-pkg:name');
    expect(listing.task.en).toBe('rox.unknown-future-pkg:summary');
  });
});
