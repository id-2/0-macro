// Skill catalog loader and filter helpers for `rox.skills-matt-pocock`.
import manifest from './rox-extension.json';

export interface SkillEntry {
  readonly id: string;
  readonly titleKey: string;
  readonly name: string;
  readonly description: string;
  readonly markdown: string;
  readonly markdownBytes: number;
}

export interface InstructionEntry {
  readonly id: string;
  readonly titleKey: string;
  readonly text: string;
  readonly textBytes: number;
}

export function utf8ByteLength(text: string): number {
  return new TextEncoder().encode(text).byteLength;
}

export function listPackSkills(): readonly SkillEntry[] {
  return manifest.contributions
    .filter((entry) => entry.kind === 'agentSkill')
    .map((entry) => {
      const markdown = entry.markdown ?? '';
      return {
        id: entry.id,
        titleKey: entry.titleKey ?? '',
        name: entry.name ?? entry.id,
        description: entry.description ?? '',
        markdown,
        markdownBytes: utf8ByteLength(markdown),
      };
    });
}

export function getPackInstructions(): InstructionEntry | null {
  const entry = manifest.contributions.find(
    (item) => item.kind === 'agentInstructions'
  );
  if (!entry) return null;
  const text = entry.text ?? '';
  return {
    id: entry.id,
    titleKey: entry.titleKey ?? '',
    text,
    textBytes: utf8ByteLength(text),
  };
}

export function filterSkills(
  skills: readonly SkillEntry[],
  query: string
): readonly SkillEntry[] {
  const needle = query.trim().toLowerCase();
  if (needle.length === 0) return skills;
  return skills.filter(
    (skill) =>
      skill.name.toLowerCase().includes(needle) ||
      skill.description.toLowerCase().includes(needle) ||
      skill.markdown.toLowerCase().includes(needle)
  );
}
