import {
  type Catalog,
  type CatalogPackage,
  GROUPS,
  type GroupId,
  PERMISSIONS,
  type Permission,
  PLATFORMS,
  type Platform,
  packageSlug,
} from '../../src/features/plugins/core/catalog';

interface IndexRelease {
  version: string;
  state: string;
  publishedAt: string;
  platforms: string[];
  permissions: string[];
}

export interface IndexPackage {
  id: string;
  publisher: { name: string };
  source: { kind: string; upstream?: { repository: string } };
  license: string;
  card: {
    icon?: string;
    categories?: string[];
    locales: Record<string, { name: string; summary: string } | undefined>;
  };
  /** Highest version first. */
  releases: IndexRelease[];
}

/** The parts of `extensions/index` the page needs. */
export interface CatalogSources {
  packages: IndexPackage[];
  /** `entries` of revocations.json: a release can be withdrawn there first. */
  revocations: { id: string; version: string }[];
  /** Card texts from `extensions/locales/ru`. */
  locales: {
    card_name?: string;
    card_summary?: string;
    card_description?: string;
  }[];
  /** Names of the services a bot is made for; undefined for an unknown bot. */
  botServices: (id: string) => string[] | undefined;
  /** SVG path data for an icon name of the card, if there is such an icon. */
  icon: (name: string) => string | undefined;
}

/** The first group with a category of the package wins. */
const GROUP_CATEGORIES: [GroupId, string[]][] = [
  ['look', ['appearance', 'localization', 'accessibility']],
  [
    'connect',
    ['connections', 'connectors', 'integrations', 'import', 'extensions'],
  ],
  [
    'docs',
    [
      'documents',
      'preview',
      'data',
      'notes',
      'research',
      'knowledge',
      'media',
      'diagrams',
      'design',
    ],
  ],
  ['watch', ['monitoring', 'observability', 'reporting']],
  ['dev', ['development', 'developer', 'git', 'code', 'builds', 'specs']],
  [
    'work',
    [
      'chat',
      'tasks',
      'messaging',
      'navigation',
      'utilities',
      'productivity',
      'audio',
      'input',
    ],
  ],
  ['agents', ['agents']],
];

/** Packages whose categories point to a less obvious place. */
const PLACED: Record<string, GroupId> = {
  'rox.im-bots': 'connect',
  'rox.connector.dingtalk': 'connect',
  'rox.connector.feishu': 'connect',
  'rox.voice-input': 'work',
  'rox.read-aloud': 'work',
  'rox.directory-finder': 'work',
  'rox.machine-files': 'dev',
  'rox.agent-terminals': 'dev',
  'rox.agentation': 'dev',
  'rox.agent-annotations': 'dev',
  'rox.factory': 'agents',
  'rox.specialists': 'agents',
  'rox.graph-studio': 'agents',
  'rox.agent-icons': 'look',
};

function groupOf(item: IndexPackage): GroupId | undefined {
  if (item.id.startsWith('rox.bots.')) return 'bots';
  return (
    PLACED[item.id] ??
    GROUP_CATEGORIES.find(([, categories]) =>
      item.card.categories?.some((category) => categories.includes(category))
    )?.[0]
  );
}

/**
 * Builds the data of the public catalog. A package without a Russian text, a
 * group, an icon or a readable permission stops the build: the page must not
 * hide what a package asks for.
 */
export function buildCatalog(sources: CatalogSources): Catalog {
  const problems: string[] = [];
  const packages: CatalogPackage[] = [];
  const icons: Record<string, string> = {};
  const revoked = new Set(
    sources.revocations.map(({ id, version }) => `${id} ${version}`)
  );
  for (const item of sources.packages) {
    const release = item.releases.find(
      ({ state, version }) =>
        state === 'published' && !revoked.has(`${item.id} ${version}`)
    );
    if (!release) continue;

    const text = item.card.locales.ru;
    // Text files do not carry the package ID, and a name can change after the
    // list is signed.
    const description =
      text &&
      sources.locales.find(
        (file) =>
          file.card_name === text.name || file.card_summary === text.summary
      )?.card_description;
    const group = groupOf(item);
    const icon = item.card.icon;
    const drawing = icon && sources.icon(icon);
    // A clean-room package names a project too, but has none of its code.
    const upstream =
      item.source.kind === 'adaptation'
        ? item.source.upstream?.repository
        : undefined;
    const services = group === 'bots' ? sources.botServices(item.id) : [];
    const missing = [
      ...(text ? [] : ['no Russian card']),
      ...(text && !description ? ['no Russian description'] : []),
      ...(group ? [] : [`no group for ${item.card.categories?.join(', ')}`]),
      ...(drawing ? [] : [`unknown icon ${icon}`]),
      ...(services ? [] : ['no template of the bot']),
      ...release.permissions
        .filter((permission) => !Object.hasOwn(PERMISSIONS, permission))
        .map((permission) => `unknown permission ${permission}`),
      ...release.platforms
        .filter((platform) => !Object.hasOwn(PLATFORMS, platform))
        .map((platform) => `unknown platform ${platform}`),
      ...(upstream && !upstream.startsWith('https://')
        ? [`upstream is not an https address: ${upstream}`]
        : []),
      ...(packages.some(({ id }) => packageSlug(id) === packageSlug(item.id))
        ? ['the address is taken by another package']
        : []),
    ];
    if (
      missing.length ||
      !text ||
      !description ||
      !group ||
      !icon ||
      !drawing
    ) {
      problems.push(`${item.id}: ${missing.join('; ')}`);
      continue;
    }

    icons[icon] = drawing;
    packages.push({
      id: item.id,
      name: text.name,
      summary: text.summary,
      description,
      group,
      icon,
      version: release.version,
      updated: release.publishedAt.slice(0, 10),
      platforms: release.platforms as Platform[],
      permissions: release.permissions as Permission[],
      license: item.license,
      author: item.publisher.name,
      ...(upstream ? { basedOn: upstream } : {}),
      ...(services?.length ? { services } : {}),
    });
  }
  if (problems.length)
    throw new Error(`The catalog is incomplete:\n${problems.join('\n')}`);

  const order = GROUPS.map((group) => group.id);
  packages.sort(
    (a, b) =>
      order.indexOf(a.group) - order.indexOf(b.group) ||
      a.name.localeCompare(b.name, 'ru')
  );
  return {
    packages,
    icons: Object.fromEntries(
      Object.entries(icons).sort(([a], [b]) => (a < b ? -1 : 1))
    ),
  };
}
