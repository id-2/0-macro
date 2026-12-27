import type {
  RegisteredSkillDetail,
  RegisteredSkillSummary,
  SkillBindingRecord,
  SkillBindingTargetKind,
  SkillScopeKind,
} from '@service-storage/skills';

export const SKILLS_FILTER_TABS = [
  'all',
  'enabled',
  'starter',
  'personal',
  'team',
] as const;

export type SkillsFilterTab = (typeof SKILLS_FILTER_TABS)[number];

export interface SkillsFilterCriteria {
  tab: SkillsFilterTab;
  query: string;
}

export interface SkillsTabCounts {
  all: number;
  enabled: number;
  starter: number;
  personal: number;
  team: number;
}

export interface SkillDraftFormValues {
  scopeKind: 'personal' | 'team';
  ownerTeamId: string;
  forkFromSkillId?: string;
  title: string;
  slug: string;
  description: string;
  tagsInput: string;
  markdownBody: string;
}

export function parseSkillsFilterTab(
  raw: string | null | undefined
): SkillsFilterTab {
  if (raw && (SKILLS_FILTER_TABS as readonly string[]).includes(raw)) {
    return raw as SkillsFilterTab;
  }
  return 'all';
}

export function matchesSkillTab(
  skill: Pick<RegisteredSkillSummary, 'scopeKind' | 'enabled' | 'archivedAt'>,
  tab: SkillsFilterTab
): boolean {
  if (skill.archivedAt) return false;
  switch (tab) {
    case 'all':
      return true;
    case 'enabled':
      return skill.enabled;
    case 'starter':
      return skill.scopeKind === 'system';
    case 'personal':
      return skill.scopeKind === 'personal';
    case 'team':
      return skill.scopeKind === 'team';
  }
}

export function filterSkillsCatalog<T extends RegisteredSkillSummary>(
  items: readonly T[],
  criteria: SkillsFilterCriteria,
  /** What the list shows for a skill, when it isn't the stored text. */
  displayText?: (item: T) => { title: string; description: string }
): T[] {
  const needle = criteria.query.trim().toLowerCase();
  return items.filter((item) => {
    if (!matchesSkillTab(item, criteria.tab)) return false;
    if (!needle) return true;
    const shown = displayText?.(item);
    return [
      item.title,
      item.slug,
      item.description,
      ...item.tags,
      shown?.title ?? '',
      shown?.description ?? '',
    ].some((text) => text.toLowerCase().includes(needle));
  });
}

export function countSkillsByTab(
  items: readonly Pick<
    RegisteredSkillSummary,
    'scopeKind' | 'enabled' | 'archivedAt'
  >[]
): SkillsTabCounts {
  const counts: SkillsTabCounts = {
    all: 0,
    enabled: 0,
    starter: 0,
    personal: 0,
    team: 0,
  };
  for (const item of items) {
    if (item.archivedAt) continue;
    counts.all += 1;
    if (item.enabled) counts.enabled += 1;
    if (item.scopeKind === 'system') counts.starter += 1;
    if (item.scopeKind === 'personal') counts.personal += 1;
    if (item.scopeKind === 'team') counts.team += 1;
  }
  return counts;
}

export function shortSha256(digest: string, prefixLength = 12): string {
  const normalized = digest.trim().toLowerCase();
  return normalized.slice(0, Math.max(6, prefixLength));
}

export function isValidSha256Hex(digest: string): boolean {
  return /^[0-9a-f]{64}$/i.test(digest.trim());
}

export function parseSkillTagsInput(raw: string): string[] {
  const seen = new Set<string>();
  const tags: string[] = [];
  for (const part of raw.split(',')) {
    const clean = part.trim().toLowerCase();
    if (!clean || seen.has(clean)) continue;
    seen.add(clean);
    tags.push(clean);
  }
  return tags;
}

export function isReadOnlySkillScope(scopeKind: SkillScopeKind): boolean {
  return scopeKind === 'system' || scopeKind === 'extension';
}

export function createEmptySkillDraft(): SkillDraftFormValues {
  return {
    scopeKind: 'personal',
    ownerTeamId: '',
    title: '',
    slug: '',
    description: '',
    tagsInput: '',
    markdownBody: '',
  };
}

export function buildForkDraft(
  source: Pick<
    RegisteredSkillDetail,
    'id' | 'slug' | 'title' | 'description' | 'tags' | 'latestMarkdownBody'
  >,
  /** The copy's name and description, when the source is shown translated. */
  copyText?: { title: string; description: string }
): SkillDraftFormValues {
  const filteredTags = source.tags.filter((tag) => tag !== 'starter');
  return {
    scopeKind: 'personal',
    ownerTeamId: '',
    forkFromSkillId: source.id,
    title: copyText?.title ?? `${source.title} (Fork)`,
    slug: `${source.slug}-fork`,
    description: copyText?.description ?? source.description,
    tagsInput: filteredTags.join(', '),
    markdownBody: source.latestMarkdownBody,
  };
}

export function buildEditRevisionDraft(
  source: Pick<
    RegisteredSkillDetail,
    | 'scopeKind'
    | 'ownerTeamId'
    | 'slug'
    | 'title'
    | 'description'
    | 'tags'
    | 'latestMarkdownBody'
  >
): SkillDraftFormValues {
  return {
    scopeKind: source.scopeKind === 'team' ? 'team' : 'personal',
    ownerTeamId: source.ownerTeamId ?? '',
    title: source.title,
    slug: source.slug,
    description: source.description,
    tagsInput: source.tags.join(', '),
    markdownBody: source.latestMarkdownBody,
  };
}

/**
 * Splits leading YAML frontmatter (`--- ... ---`) from the Markdown after it.
 * Pass `title` to also drop a first heading that only repeats it.
 */
export function splitSkillMarkdown(
  rawMarkdown: string,
  title?: string
): { frontmatterEntries: Array<[string, string]>; body: string } {
  const lines = rawMarkdown.replace(/\r\n/g, '\n').split('\n');
  const frontmatterEntries: Array<[string, string]> = [];
  let start = 0;

  if (lines[0]?.trim() === '---') {
    const end = lines.findIndex((line, i) => i > 0 && line.trim() === '---');
    if (end !== -1) {
      for (const line of lines.slice(1, end)) {
        const sep = line.indexOf(':');
        const key = line.slice(0, Math.max(0, sep)).trim();
        if (!key) continue;
        const value = line.slice(sep + 1).trim();
        frontmatterEntries.push([key, value.replace(/^["']|["']$/g, '')]);
      }
      start = end + 1;
    }
  }

  while (start < lines.length && !lines[start]?.trim()) start += 1;
  const heading = /^#\s+(.+?)\s*$/.exec(lines[start] ?? '')?.[1];
  if (title && heading === title.trim()) start += 1;
  return { frontmatterEntries, body: lines.slice(start).join('\n').trim() };
}

/** Whether the open skill is one the list currently shows, and if not, why. */
export type OpenSkillVisibility =
  | 'listed'
  | 'outside-tab'
  | 'outside-search'
  | 'unknown';

/**
 * The open skill stays open when the filter changes, so half-made changes in
 * its panel survive; the view says why the list no longer shows it.
 */
export function openSkillVisibility(
  items: readonly RegisteredSkillSummary[],
  shown: readonly Pick<RegisteredSkillSummary, 'id'>[],
  skillId: string | undefined,
  tab: SkillsFilterTab
): OpenSkillVisibility {
  if (shown.some((item) => item.id === skillId)) return 'listed';
  const open = items.find((item) => item.id === skillId);
  if (!open) return 'unknown';
  return matchesSkillTab(open, tab) ? 'outside-search' : 'outside-tab';
}

const CYRILLIC_TO_LATIN: Record<string, string> = {
  а: 'a',
  б: 'b',
  в: 'v',
  г: 'g',
  д: 'd',
  е: 'e',
  ё: 'e',
  ж: 'zh',
  з: 'z',
  и: 'i',
  й: 'y',
  к: 'k',
  л: 'l',
  м: 'm',
  н: 'n',
  о: 'o',
  п: 'p',
  р: 'r',
  с: 's',
  т: 't',
  у: 'u',
  ф: 'f',
  х: 'kh',
  ц: 'ts',
  ч: 'ch',
  ш: 'sh',
  щ: 'shch',
  ъ: '',
  ы: 'y',
  ь: '',
  э: 'e',
  ю: 'yu',
  я: 'ya',
};

const MAX_SLUG_LENGTH = 128;

/**
 * The slug to send for a title. The server keeps only ASCII letters and digits
 * and refuses a title that has none, so Cyrillic is spelled in Latin here.
 * Empty when nothing is left to build one from.
 */
export function suggestSkillSlug(title: string): string {
  const latin = [...title.toLowerCase()]
    .map((char) => CYRILLIC_TO_LATIN[char] ?? char)
    .join('');
  return latin
    .normalize('NFKD')
    .replace(/[^a-z0-9\s_-]/g, '')
    .replace(/[\s_-]+/g, '-')
    .replace(/^-/, '')
    .slice(0, MAX_SLUG_LENGTH)
    .replace(/-$/, '');
}

export type BindingTarget = {
  kind: SkillBindingTargetKind;
  id: string;
  name: string;
  /** It runs outside Rox, where nothing reads the skills pinned to it. */
  ignoresPins?: boolean;
};

/** The name of what a binding points at; undefined when it isn't in the lists. */
export function bindingTargetName(
  binding: Pick<SkillBindingRecord, 'targetKind' | 'targetId'>,
  targets: readonly BindingTarget[]
): string | undefined {
  return targets.find(
    ({ kind, id }) => kind === binding.targetKind && id === binding.targetId
  )?.name;
}

/**
 * Whether a pin does nothing: no runtime reads a teammate's pins, or those of
 * an agent that runs outside Rox.
 */
export function isBindingIgnored(
  binding: Pick<SkillBindingRecord, 'targetKind' | 'targetId'>,
  targets: readonly BindingTarget[]
): boolean {
  return (
    binding.targetKind === 'teammate' ||
    targets.some(
      ({ kind, id, ignoresPins }) =>
        ignoresPins && kind === binding.targetKind && id === binding.targetId
    )
  );
}

/** The items of one kind a skill can still be pinned to, by name. */
export function unboundTargets(
  targets: readonly BindingTarget[],
  kind: SkillBindingTargetKind,
  bindings: readonly Pick<SkillBindingRecord, 'targetKind' | 'targetId'>[]
): BindingTarget[] {
  return targets
    .filter(
      (target) =>
        target.kind === kind &&
        !target.ignoresPins &&
        !bindings.some(
          (binding) =>
            binding.targetKind === kind && binding.targetId === target.id
        )
    )
    .sort((a, b) => a.name.localeCompare(b.name));
}
