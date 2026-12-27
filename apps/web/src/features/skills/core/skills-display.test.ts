import type { RegisteredSkillSummary } from '@service-storage/skills';
import { describe, expect, it } from 'vitest';
import { readSkillInstructions, skillDisplayText } from './builtin-skills';
import {
  type BindingTarget,
  bindingTargetName,
  filterSkillsCatalog,
  isBindingIgnored,
  openSkillVisibility,
  splitSkillMarkdown,
  suggestSkillSlug,
  unboundTargets,
} from './skills-catalog';

const summary = (
  overrides: Partial<RegisteredSkillSummary> = {}
): RegisteredSkillSummary => ({
  id: 'skill-1',
  slug: 'catch-me-up',
  scopeKind: 'system',
  title: 'Catch Me Up',
  description: 'English description',
  tags: [],
  latestRevisionId: 'rev-1',
  latestRevisionNumber: 1,
  latestContentSha256: 'a'.repeat(64),
  enabled: true,
  activeBindingsCount: 0,
  createdAt: '2026-12-20T00:00:00Z',
  updatedAt: '2026-12-20T00:00:00Z',
  ...overrides,
});

describe('built-in skill translations', () => {
  it('names a built-in skill in the interface language', () => {
    expect(skillDisplayText(summary(), 'ru').title).not.toBe('Catch Me Up');
    expect(skillDisplayText(summary(), 'en').title).toBe('Catch Me Up');
  });

  it("never translates a person's own skill, even under the same slug", () => {
    const own = summary({ scopeKind: 'personal' });
    expect(skillDisplayText(own, 'ru').title).toBe('Catch Me Up');
    expect(readSkillInstructions(own, own.latestContentSha256, 'ru').kind).toBe(
      'none'
    );
  });

  it('shows no translation for a revision it was not made from', () => {
    expect(readSkillInstructions(summary(), 'f'.repeat(64), 'ru').kind).toBe(
      'outdated'
    );
  });
});

describe('splitSkillMarkdown', () => {
  it('separates frontmatter and drops a heading that repeats the title', () => {
    const parts = splitSkillMarkdown(
      '---\nname: digest\n---\n# Digest\nUse **bold** and `code`.',
      'Digest'
    );
    expect(parts.frontmatterEntries).toEqual([['name', 'digest']]);
    expect(parts.body.trim()).toBe('Use **bold** and `code`.');
  });

  it('keeps a hash line that is not a heading', () => {
    expect(splitSkillMarkdown('#tag line\nnext').body).toContain('#tag line');
  });
});

describe('openSkillVisibility', () => {
  it('says why the open skill is not in the list', () => {
    const builtIn = summary();
    expect(openSkillVisibility([builtIn], [builtIn], 'skill-1', 'all')).toBe(
      'listed'
    );
    expect(openSkillVisibility([builtIn], [], 'skill-1', 'personal')).toBe(
      'outside-tab'
    );
    expect(openSkillVisibility([builtIn], [], 'skill-1', 'all')).toBe(
      'outside-search'
    );
    expect(openSkillVisibility([], [], 'skill-1', 'all')).toBe('unknown');
  });
});

describe('suggestSkillSlug', () => {
  it('gives a Cyrillic title a slug the server accepts', () => {
    expect(suggestSkillSlug('Дайджест задач: щит')).toMatch(
      /^[a-z0-9]+(-[a-z0-9]+)*$/
    );
  });

  it('gives nothing when the title has no letters to use', () => {
    expect(suggestSkillSlug('— !')).toBe('');
  });
});

describe('binding targets', () => {
  const targets: BindingTarget[] = [
    { kind: 'agent', id: 'bot-1', name: 'Research' },
    { kind: 'agent', id: 'bot-2', name: 'Support' },
    { kind: 'routine', id: 'bot-1', name: 'Morning digest' },
  ];
  const binding = {
    id: 'binding-1',
    skillId: 'skill-1',
    targetKind: 'agent' as const,
    targetId: 'bot-1',
    pinnedRevisionId: 'rev-1',
    pinnedRevisionNumber: 1,
    createdAt: '2026-12-20T00:00:00Z',
  };

  it('names a target by kind and id together', () => {
    expect(bindingTargetName(binding, targets)).toBe('Research');
    expect(
      bindingTargetName({ ...binding, targetId: 'gone' }, targets)
    ).toBeUndefined();
  });

  it('offers only targets of the kind that are not pinned yet', () => {
    expect(
      unboundTargets(targets, 'agent', [binding]).map(({ id }) => id)
    ).toEqual(['bot-2']);
    expect(unboundTargets(targets, 'routine', [binding])).toHaveLength(1);
  });

  it('neither offers nor trusts a pin that nothing reads', () => {
    const elsewhere = targets.map((target) => ({
      ...target,
      ignoresPins: target.name === 'Support',
    }));
    expect(unboundTargets(elsewhere, 'agent', []).map(({ id }) => id)).toEqual([
      'bot-1',
    ]);
    expect(isBindingIgnored(binding, elsewhere)).toBe(false);
    expect(isBindingIgnored({ ...binding, targetId: 'bot-2' }, elsewhere)).toBe(
      true
    );
    expect(
      isBindingIgnored({ ...binding, targetKind: 'teammate' }, elsewhere)
    ).toBe(true);
  });
});

describe('searching translated names', () => {
  it('finds a skill by the name shown and by its original', () => {
    const skill = summary();
    const shown = (item: RegisteredSkillSummary) =>
      skillDisplayText(item, 'ru');
    for (const query of [shown(skill).title.toLowerCase(), 'catch me'])
      expect(
        filterSkillsCatalog([skill], { tab: 'all', query }, shown)
      ).toHaveLength(1);
  });
});
