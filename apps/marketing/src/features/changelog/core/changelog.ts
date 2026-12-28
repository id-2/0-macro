/** The badge of an entry, in the order entries are listed inside a release. */
export const CHANGE_KINDS = ['new', 'improved', 'fixed'] as const;
export type ChangeKind = (typeof CHANGE_KINDS)[number];

export const KIND_LABELS: Record<ChangeKind, string> = {
  new: 'Новое',
  improved: 'Улучшено',
  fixed: 'Исправлено',
};

/** Parts of the product a reader can filter by. Notes may use no other names. */
export const CHANGE_AREAS = [
  'Главная',
  'Почта',
  'Чат',
  'Документы',
  'Задачи',
  'Календарь',
  'Звонки',
  'CRM',
  'Диск',
  'База знаний',
  'Агенты',
  'Навыки и расширения',
  'Поиск',
  'Лента',
  'Подключения',
  'Настройки',
  'Навигация',
] as const;
export type ChangeArea = (typeof CHANGE_AREAS)[number];

export interface ChangeEntry {
  kind: ChangeKind;
  areas: ChangeArea[];
  title: string;
  text: string;
  /** The merged pull request the entry comes from. */
  pull: number;
}

export interface ChangelogRelease {
  /** The commit the live app reported when the release was first seen. */
  sha: string;
  /** Build day in Moscow time, YYYY-MM-DD. */
  date: string;
  /** Every pull request this release brought, listed on the page or not. */
  pulls: number[];
  entries: ChangeEntry[];
}

export interface Changelog {
  repository: string;
  /** Pull requests already contained in this commit are not listed. */
  since: string;
  /** Newest first. */
  releases: ChangelogRelease[];
}

export interface ChangeFilter {
  kind?: ChangeKind;
  area?: ChangeArea;
}

/** Releases with the entries that match, without the ones left empty. */
export function filterReleases(
  releases: ChangelogRelease[],
  filter: ChangeFilter
): ChangelogRelease[] {
  return releases
    .map((release) => ({
      ...release,
      entries: release.entries.filter(
        (entry) =>
          (!filter.kind || entry.kind === filter.kind) &&
          (!filter.area || entry.areas.includes(filter.area))
      ),
    }))
    .filter((release) => release.entries.length > 0);
}

/** Areas that have at least one entry, in the fixed order of the product. */
export function usedAreas(releases: ChangelogRelease[]): ChangeArea[] {
  const used = new Set(
    releases.flatMap((release) =>
      release.entries.flatMap((entry) => entry.areas)
    )
  );
  return CHANGE_AREAS.filter((area) => used.has(area));
}

/** Reads the filter from the page address; unknown values are ignored. */
export function parseFilter(search: string): ChangeFilter {
  const params = new URLSearchParams(search);
  return {
    kind: CHANGE_KINDS.find((kind) => kind === params.get('type')),
    area: CHANGE_AREAS.find((area) => area === params.get('area')),
  };
}

const PLURAL = new Intl.PluralRules('ru');

/** «1 изменение», «3 изменения», «12 изменений». */
export function countChanges(count: number): string {
  const forms: Partial<Record<Intl.LDMLPluralRule, string>> = {
    one: 'изменение',
    few: 'изменения',
  };
  return `${count} ${forms[PLURAL.select(count)] ?? 'изменений'}`;
}

/** The heading of a release: its first entry, and how many more there are. */
export function releaseHeading(release: ChangelogRelease): string {
  const [first, ...rest] = release.entries;
  if (!first) return '';
  if (rest.length === 0) return first.title;
  return `${first.title} и ещё ${countChanges(rest.length)}`;
}

const DAY = new Intl.DateTimeFormat('ru-RU', {
  day: 'numeric',
  month: 'long',
  year: 'numeric',
  timeZone: 'UTC',
});

/** «28 декабря 2026» for a YYYY-MM-DD day. */
export function formatDay(day: string): string {
  return DAY.format(new Date(`${day}T00:00:00Z`)).replace(/\s*г\.$/, '');
}

/** A link target that stays the same when later releases are added. */
export function releaseAnchor(release: ChangelogRelease): string {
  return `${release.date}-${release.sha.slice(0, 7)}`;
}
