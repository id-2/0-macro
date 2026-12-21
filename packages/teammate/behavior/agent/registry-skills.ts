/**
 * Skills from Macro's skills registry: the personal and team skills the
 * agent's account can see and has switched on, written as Agent Skills
 * (`<slug>/SKILL.md`) into a directory every Pi session loads beside the
 * packaged ones. A team skill an owner writes in Macro reaches the agent on
 * its next wake; one switched off or archived leaves it.
 */
import type { Macro } from '@rox-one/sdk';
import type { Disk } from '../context/disk.ts';

/** A registry skill as the agent loads it. */
export type RegistrySkill = {
  /** Its slug: the directory name and the `name` in its SKILL.md. */
  readonly slug: string;
  readonly title: string;
  /** "Use when …", or empty. */
  readonly description: string;
  /** The latest revision's Markdown instructions. */
  readonly markdown: string;
};

/** The most registry skills one wake lists, newest first. */
export const mostRegistrySkills = 50;

/** How long a synced directory stands before the next session reads the registry again. */
export const registryRefreshMs = 5 * 60 * 1000;

/** A slug the Agent Skills loader accepts as a directory and skill name. */
const validSlug = /^[a-z0-9][a-z0-9-]{0,63}$/;

/** A leading frontmatter block: the file gets its own in its place. */
const frontmatter = /^---\r?\n[\s\S]*?\r?\n---\r?\n?/;

/**
 * The SKILL.md of `skill`: frontmatter naming it and saying when to use it,
 * then its instructions. JSON strings are valid YAML scalars, so any title
 * or description stays one line of frontmatter.
 */
export const skillMarkdown = (skill: RegistrySkill): string =>
  [
    '---',
    `name: ${skill.slug}`,
    `description: ${JSON.stringify(skill.description.trim() || skill.title)}`,
    '---',
    '',
    skill.markdown.replace(frontmatter, '').trim(),
    '',
  ].join('\n');

/** The registry skills the agent's account has on, newest first. */
export const listRegistrySkills = async (
  macro: Macro
): Promise<readonly RegistrySkill[]> => {
  const listed = (await macro.skills.list({ enabledOnly: true })).slice(
    0,
    mostRegistrySkills
  );
  const skills = await Promise.all(
    listed.map(async (skill): Promise<RegistrySkill | undefined> => {
      // Rox's own starter and extension skills are for Rox's agent.
      const scope = await skill.scopeKind();
      if (scope !== 'personal' && scope !== 'team') return undefined;
      const slug = await skill.slug();
      if (!validSlug.test(slug)) return undefined;
      const [title, description, markdown] = await Promise.all([
        skill.title(),
        skill.description(),
        skill.latestMarkdownBody(),
      ]);
      return { slug, title, description, markdown };
    })
  );
  return skills.filter((skill) => skill !== undefined);
};

/**
 * Write `skills` into `directory`, one `<slug>/SKILL.md` each, and remove
 * the directories of skills no longer listed. The directory exists after,
 * empty when there are none.
 */
export const writeRegistrySkills = async ({
  disk,
  join,
  directory,
  skills,
}: {
  readonly disk: Pick<Disk, 'write' | 'list' | 'remove' | 'makeDirectory'>;
  readonly join: (...parts: readonly string[]) => string;
  readonly directory: string;
  readonly skills: readonly RegistrySkill[];
}): Promise<void> => {
  await disk.makeDirectory(directory);
  const wanted = new Set(skills.map((skill) => skill.slug));
  for (const name of await disk.list(directory))
    if (!wanted.has(name)) await disk.remove(join(directory, name));
  for (const skill of skills)
    await disk.write(join(directory, skill.slug, 'SKILL.md'), skillMarkdown(skill));
};

/**
 * Refresh the registry skills before a session opens, at most once per
 * [`registryRefreshMs`]. The registry is optional: when it can't be read the
 * session opens with what the directory last held, and `failed` hears why.
 */
export const registryRefresher = ({
  read,
  write,
  now,
  failed,
}: {
  readonly read: () => Promise<readonly RegistrySkill[]>;
  readonly write: (skills: readonly RegistrySkill[]) => Promise<void>;
  readonly now: () => number;
  readonly failed: (error: unknown) => void;
}): (() => Promise<void>) => {
  let refreshed: number | undefined;
  return async () => {
    const at = now();
    if (refreshed !== undefined && at - refreshed < registryRefreshMs) return;
    try {
      await write(await read());
      refreshed = at;
    } catch (error) {
      failed(error);
    }
  };
};
