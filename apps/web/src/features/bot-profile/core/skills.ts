export type SkillListingLike = {
  id: string;
  name: string;
  description?: string | null;
  builtIn: boolean;
};

export type BotSkill = {
  id: string;
  name: string;
  description?: string;
  builtIn: boolean;
  enabled: boolean;
};

/** The owner's skills with this bot's switches. A skill the bot has no switch
 *  for is on. */
export function botSkills(
  skills: readonly SkillListingLike[],
  switches: readonly { skillId: string; enabled: boolean }[]
): BotSkill[] {
  const enabled = new Map(
    switches.map((entry) => [entry.skillId, entry.enabled])
  );
  return skills.map((skill) => ({
    id: skill.id,
    name: skill.name,
    description: skill.description ?? undefined,
    builtIn: skill.builtIn,
    enabled: enabled.get(skill.id) ?? true,
  }));
}
