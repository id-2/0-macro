import { expect, test } from 'bun:test';
import { join, memoryDisk } from '../../context/test/fakes.ts';
import {
  type RegistrySkill,
  registryRefresher,
  registryRefreshMs,
  skillMarkdown,
  writeRegistrySkills,
} from '../registry-skills.ts';

const skill = (slug: string, markdown = `Do ${slug}.`): RegistrySkill => ({
  slug,
  title: `Title "${slug}"`,
  description: '',
  markdown,
});

test('a registry skill becomes an Agent Skill named by its slug, its own frontmatter replaced', () => {
  const text = skillMarkdown({
    ...skill('brand-voice', '---\nname: other\n---\nWrite warmly.\n'),
    description: 'Use when: writing to customers',
  });

  expect(text).toBe(
    [
      '---',
      'name: brand-voice',
      'description: "Use when: writing to customers"',
      '---',
      '',
      'Write warmly.',
      '',
    ].join('\n')
  );
  // A skill without a description is described by its title, quoted.
  expect(skillMarkdown(skill('plain'))).toContain(
    'description: "Title \\"plain\\""'
  );
});

test('writing the registry skills replaces what the directory held', async () => {
  const disk = memoryDisk({ '/skills/gone/SKILL.md': 'old' });

  await writeRegistrySkills({
    disk,
    join,
    directory: '/skills',
    skills: [skill('kept'), skill('new')],
  });

  expect([...disk.files.keys()].sort()).toEqual([
    '/skills/kept/SKILL.md',
    '/skills/new/SKILL.md',
  ]);
  expect(disk.files.get('/skills/new/SKILL.md')).toContain('Do new.');
});

test('the registry is read again only once the refresh interval passes, and a failure keeps what was there', async () => {
  let now = 0;
  let reads = 0;
  const written: (readonly RegistrySkill[])[] = [];
  const failures: unknown[] = [];
  let failing = false;
  const refresh = registryRefresher({
    read: async () => {
      reads += 1;
      if (failing) throw new Error('registry unavailable');
      return [skill('one')];
    },
    write: async (skills) => {
      written.push(skills);
    },
    now: () => now,
    failed: (error) => failures.push(error),
  });

  await refresh();
  await refresh();
  expect(reads).toBe(1);

  now += registryRefreshMs;
  failing = true;
  await refresh();
  expect(written).toHaveLength(1);
  expect(failures).toHaveLength(1);

  // A failed read is tried again on the next session.
  failing = false;
  await refresh();
  expect(reads).toBe(3);
  expect(written).toHaveLength(2);
});
