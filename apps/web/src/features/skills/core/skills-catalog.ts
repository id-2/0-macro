import type {
  RegisteredSkillDetail,
  RegisteredSkillSummary,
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

export type MarkdownBlock =
  | { kind: 'heading'; level: 1 | 2 | 3; text: string }
  | { kind: 'unordered-list'; items: string[] }
  | { kind: 'ordered-list'; items: string[] }
  | { kind: 'code'; language: string; code: string }
  | { kind: 'paragraph'; text: string };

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
  criteria: SkillsFilterCriteria
): T[] {
  const needle = criteria.query.trim().toLowerCase();
  return items.filter((item) => {
    if (!matchesSkillTab(item, criteria.tab)) return false;
    if (!needle) return true;
    return (
      item.title.toLowerCase().includes(needle) ||
      item.slug.toLowerCase().includes(needle) ||
      item.description.toLowerCase().includes(needle) ||
      item.tags.some((tag) => tag.toLowerCase().includes(needle))
    );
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
  >
): SkillDraftFormValues {
  const filteredTags = source.tags.filter((tag) => tag !== 'starter');
  return {
    scopeKind: 'personal',
    ownerTeamId: '',
    forkFromSkillId: source.id,
    title: `${source.title} (Fork)`,
    slug: `${source.slug}-fork`,
    description: source.description,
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

/** Strip leading YAML frontmatter (`--- ... ---`) and parse safe structured Markdown blocks. */
export function parseMarkdownBlocks(rawMarkdown: string): {
  frontmatterEntries: Array<[string, string]>;
  blocks: MarkdownBlock[];
} {
  const lines = rawMarkdown.replace(/\r\n/g, '\n').split('\n');
  let cursor = 0;
  const frontmatterEntries: Array<[string, string]> = [];

  if (lines[0]?.trim() === '---') {
    let endIdx = -1;
    for (let i = 1; i < lines.length; i += 1) {
      if (lines[i]?.trim() === '---') {
        endIdx = i;
        break;
      }
    }
    if (endIdx !== -1) {
      for (let i = 1; i < endIdx; i += 1) {
        const line = lines[i]?.trim() ?? '';
        const sep = line.indexOf(':');
        if (sep > 0) {
          const key = line.slice(0, sep).trim();
          const val = line
            .slice(sep + 1)
            .trim()
            .replace(/^["']|["']$/g, '');
          if (key) frontmatterEntries.push([key, val]);
        }
      }
      cursor = endIdx + 1;
    }
  }

  const blocks: MarkdownBlock[] = [];
  while (cursor < lines.length) {
    const line = lines[cursor] ?? '';
    const trimmed = line.trim();

    if (!trimmed) {
      cursor += 1;
      continue;
    }

    if (trimmed.startsWith('```')) {
      const language = trimmed.slice(3).trim();
      cursor += 1;
      const codeLines: string[] = [];
      while (
        cursor < lines.length &&
        !(lines[cursor] ?? '').trim().startsWith('```')
      ) {
        codeLines.push(lines[cursor] ?? '');
        cursor += 1;
      }
      if (cursor < lines.length) cursor += 1;
      blocks.push({ kind: 'code', language, code: codeLines.join('\n') });
      continue;
    }

    const headingMatch = /^(#{1,3})\s+(.+)$/.exec(trimmed);
    if (headingMatch) {
      const level = Math.min(3, headingMatch[1].length) as 1 | 2 | 3;
      blocks.push({ kind: 'heading', level, text: headingMatch[2].trim() });
      cursor += 1;
      continue;
    }

    if (/^[-*]\s+/.test(trimmed)) {
      const items: string[] = [];
      while (
        cursor < lines.length &&
        /^[-*]\s+/.test((lines[cursor] ?? '').trim())
      ) {
        items.push((lines[cursor] ?? '').trim().replace(/^[-*]\s+/, ''));
        cursor += 1;
      }
      blocks.push({ kind: 'unordered-list', items });
      continue;
    }

    if (/^\d+\.\s+/.test(trimmed)) {
      const items: string[] = [];
      while (
        cursor < lines.length &&
        /^\d+\.\s+/.test((lines[cursor] ?? '').trim())
      ) {
        items.push((lines[cursor] ?? '').trim().replace(/^\d+\.\s+/, ''));
        cursor += 1;
      }
      blocks.push({ kind: 'ordered-list', items });
      continue;
    }

    const paragraphLines: string[] = [];
    while (
      cursor < lines.length &&
      (lines[cursor] ?? '').trim() !== '' &&
      !(lines[cursor] ?? '').trim().startsWith('#') &&
      !(lines[cursor] ?? '').trim().startsWith('```') &&
      !/^[-*]\s+/.test((lines[cursor] ?? '').trim()) &&
      !/^\d+\.\s+/.test((lines[cursor] ?? '').trim())
    ) {
      paragraphLines.push((lines[cursor] ?? '').trim());
      cursor += 1;
    }
    blocks.push({ kind: 'paragraph', text: paragraphLines.join(' ') });
  }

  return { frontmatterEntries, blocks };
}
