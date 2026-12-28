import { describe, expect, it } from 'vitest';
import {
  byReach,
  permissionReach,
} from '../../../web/src/features/extensions/core/permission-model';
import { ruExtensionNamespaces } from '../../../web/src/lib/i18n/locales/extensions/ru';
import {
  accessSummary,
  type Catalog,
  type CatalogFilter,
  type CatalogPackage,
  countPackages,
  matchPackages,
  PERMISSIONS,
  type Permission,
  packagePath,
  parseFilter,
  REACHES,
  sortedPermissions,
} from '../../src/features/plugins/core/catalog';
import published from '../../src/features/plugins/data/catalog.json';
import { buildCatalog, type CatalogSources, type IndexPackage } from './build';
import { readCatalogSources } from './sources';

const release = (
  change: Partial<IndexPackage['releases'][number]> = {}
): IndexPackage['releases'][number] => ({
  version: '1.0.0',
  state: 'published',
  publishedAt: '2026-01-02T03:04:05Z',
  platforms: ['web'],
  permissions: ['files.read'],
  ...change,
});

const listed = (
  id: string,
  { name = id, ...change }: Partial<IndexPackage> & { name?: string } = {}
): IndexPackage => ({
  id,
  publisher: { name: 'Acme' },
  source: { kind: 'original' },
  license: 'MIT',
  card: {
    icon: 'bug',
    categories: ['code'],
    locales: { ru: { name, summary: `Кратко ${name}` } },
  },
  releases: [release()],
  ...change,
});

const build = (
  packages: IndexPackage[],
  change: Partial<CatalogSources> = {}
) =>
  buildCatalog({
    packages,
    revocations: [],
    locales: packages.map((item) => ({
      card_name: item.card.locales.ru?.name,
      card_description: `Подробно ${item.id}`,
    })),
    botServices: () => [],
    icon: (name) => (name === 'bug' ? 'M0,0' : undefined),
    ...change,
  });

describe('buildCatalog', () => {
  it('keeps what the page shows', () => {
    expect(build([listed('acme.one')])).toEqual({
      packages: [
        {
          id: 'acme.one',
          name: 'acme.one',
          summary: 'Кратко acme.one',
          description: 'Подробно acme.one',
          group: 'dev',
          icon: 'bug',
          version: '1.0.0',
          updated: '2026-01-02',
          platforms: ['web'],
          permissions: ['files.read'],
          license: 'MIT',
          author: 'Acme',
        },
      ],
      icons: { bug: 'M0,0' },
    });
  });

  it('sorts by group, then by Russian name', () => {
    const { packages } = build([
      listed('acme.b', { name: 'Яблоко' }),
      listed('acme.a', { name: 'Ёлка' }),
      listed('rox.bots.helper', { name: 'Помощник' }),
    ]);
    expect(packages.map((item) => item.name)).toEqual([
      'Помощник',
      'Ёлка',
      'Яблоко',
    ]);
  });

  it('shows the highest release that is not withdrawn', () => {
    const item = listed('acme.one', {
      releases: [
        release({ version: '3.0.0' }),
        release({ version: '2.0.0', state: 'revoked' }),
        release({ version: '1.10.0' }),
        release({ version: '1.9.0' }),
      ],
    });
    expect(build([item]).packages[0].version).toBe('3.0.0');
    // The list of withdrawn releases can be newer than the signed index.
    const revocations = [{ id: 'acme.one', version: '3.0.0' }];
    expect(build([item], { revocations }).packages[0].version).toBe('1.10.0');
  });

  it('leaves out a package with no release left, even an unreadable one', () => {
    const item = listed('acme.one', {
      card: { locales: {} },
      releases: [release({ state: 'revoked' })],
    });
    expect(build([item]).packages).toEqual([]);
  });

  it('finds the description after the name was changed', () => {
    const { packages } = build([listed('acme.one')], {
      locales: [
        {
          card_name: 'Новое имя',
          card_summary: 'Кратко acme.one',
          card_description: 'Описание',
        },
      ],
    });
    expect(packages[0].description).toBe('Описание');
  });

  it('names the project of an adaptation, not of a clean-room package', () => {
    const upstream = { repository: 'https://example.com/a/b' };
    const { packages } = build([
      listed('acme.a', { source: { kind: 'adaptation', upstream } }),
      listed('acme.b', { source: { kind: 'clean-room', upstream } }),
    ]);
    expect(packages.map((item) => item.basedOn)).toEqual([
      'https://example.com/a/b',
      undefined,
    ]);
  });

  it('names the services a bot is made for', () => {
    const bot = listed('rox.bots.helper');
    const { packages } = build([bot], { botServices: () => ['Todoist'] });
    expect(packages[0].services).toEqual(['Todoist']);
    expect(() => build([bot], { botServices: () => undefined })).toThrow(
      'no template of the bot'
    );
  });

  const card = listed('acme.one').card;
  it.each<[string, Partial<IndexPackage>, string]>([
    [
      'permission',
      { releases: [release({ permissions: ['toString', 'files.read'] })] },
      'unknown permission toString',
    ],
    [
      'platform',
      { releases: [release({ platforms: ['watch'] })] },
      'unknown platform watch',
    ],
    ['group', { card: { ...card, categories: ['cooking'] } }, 'cooking'],
    ['icon', { card: { ...card, icon: 'spaceship' } }, 'spaceship'],
    ['Russian card', { card: { ...card, locales: {} } }, 'no Russian card'],
    [
      'safe address of the original',
      {
        source: {
          kind: 'adaptation',
          upstream: { repository: 'javascript:alert(1)' },
        },
      },
      'not an https address',
    ],
  ])('stops at a package without a known %s', (_, change, message) => {
    expect(() =>
      build([listed('acme.ok'), listed('acme.one', change)])
    ).toThrow(
      new RegExp(`^The catalog is incomplete:\nacme\\.one: .*${message}`)
    );
  });

  it('stops when a package has no description or shares an address', () => {
    expect(() => build([listed('acme.one')], { locales: [] })).toThrow(
      'no Russian description'
    );
    expect(() => build([listed('acme.a.b'), listed('acme.a-b')])).toThrow(
      'the address is taken'
    );
  });
});

const { packages, icons } = published as Catalog;

describe('published catalog', () => {
  it('is up to date with the signed list (run `bun run plugins`)', () => {
    expect(published).toEqual(buildCatalog(readCatalogSources()));
  });

  it('explains permissions with the words of the app', () => {
    const texts: Record<string, string> = ruExtensionNamespaces.extensions;
    const title = (name: string) =>
      texts[`reach${name[0].toUpperCase()}${name.slice(1)}`];
    for (const [id, { reach, text }] of Object.entries(PERMISSIONS)) {
      expect(text).toBe(texts[`cap_${id.replace('.', '_')}`]);
      expect(reach).toBe(permissionReach(id));
    }
    for (const [reach, text] of Object.entries(REACHES))
      expect(text).toBe(title(reach));
    const ids = Object.keys(PERMISSIONS) as Permission[];
    expect(sortedPermissions(entry({ permissions: ids }))).toEqual(
      byReach(ids, (id) => id).map((id) => PERMISSIONS[id])
    );
  });

  it('has a drawing for every package', () => {
    for (const item of packages) expect(icons[item.icon]).toMatch(/^M/);
  });
});

const entry = (change: Partial<CatalogPackage>): CatalogPackage => ({
  id: 'acme.one',
  name: 'Одно',
  summary: '',
  description: '',
  group: 'dev',
  icon: 'bug',
  version: '1.0.0',
  updated: '2026-01-02',
  platforms: ['web'],
  permissions: ['files.read'],
  license: 'MIT',
  author: 'Acme',
  ...change,
});

describe('catalog filter', () => {
  const calls = entry({ id: 'acme.calls', name: 'Учёт звонков' });
  const mail = entry({
    id: 'acme.mail',
    name: 'Письма',
    platforms: ['web', 'ios'],
    permissions: [],
  });
  const bot = entry({
    id: 'acme.bot',
    name: 'Помощник',
    group: 'bots',
    permissions: [],
  });
  const find = (change: Partial<CatalogFilter>) =>
    matchPackages([calls, mail, bot], { query: '', free: false, ...change });

  it('finds every word, in any order and with either spelling of ё', () => {
    expect(find({ query: '  ЗВОНКОВ учет ' })).toEqual([calls]);
    expect(find({ query: 'acme.mail' })).toEqual([mail]);
    expect(find({ query: 'боты' })).toEqual([bot]);
    expect(find({ query: 'учёт письма' })).toEqual([]);
  });

  it('narrows by type, platform and access', () => {
    expect(find({ type: 'bot' })).toEqual([bot]);
    expect(find({ type: 'extension' })).toEqual([calls, mail]);
    expect(find({ platform: 'ios' })).toEqual([mail]);
    expect(find({ free: true })).toEqual([mail]);
  });

  it('does not apply the group, which the list of groups counts', () => {
    expect(find({ group: 'bots' })).toHaveLength(3);
  });

  it('reads the address and ignores unknown values', () => {
    expect(
      parseFilter('?q=a+b&group=dev&type=bot&platform=ios&free=1')
    ).toEqual({
      query: 'a b',
      group: 'dev',
      type: 'bot',
      platform: 'ios',
      free: true,
    });
    expect(
      parseFilter('?group=toString&type=x&platform=constructor&free=yes')
    ).toEqual({ query: '', free: false });
  });
});

describe('catalog texts', () => {
  it('declines the counts', () => {
    expect([1, 3, 11, 121].map(countPackages)).toEqual([
      '1 пакет',
      '3 пакета',
      '11 пакетов',
      '121 пакет',
    ]);
    expect(accessSummary(entry({}))).toBe('Просит 1 доступ');
    expect(accessSummary(entry({ permissions: [] }))).toBe('Без доступов');
    // A new bot gets every channel and service of its owner.
    expect(accessSummary(entry({ group: 'bots', permissions: [] }))).toBe(
      'Работает с вашими доступами'
    );
  });

  it('puts the weightiest permissions first', () => {
    const item = entry({
      permissions: ['tasks.read', 'tasks.write', 'network.connect'],
    });
    expect(sortedPermissions(item).map(({ reach }) => reach)).toEqual([
      'outside',
      'change',
      'read',
    ]);
  });

  it('has no dot in the address of a package', () => {
    expect(packagePath(entry({ id: 'acme.a.b' }))).toBe('/plugins/acme-a-b');
  });
});
