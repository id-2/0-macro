/**
 * People who signed up before 2026-12-28 may have a private support channel,
 * owned by them and named `Rox Support x <email local part>` (or legacy
 * `Macro Support x <email local part>`). New accounts get none. Nothing else
 * marks it, so it is found by that name and owner.
 * People who answered support belong to many such channels and own none; for
 * them the link opens the most recently active one.
 */
const SUPPORT_CHANNEL_NAME_PREFIXES = [
  'Rox Support x ',
  'Macro Support x ',
] as const;

type ChannelSummary = {
  id: string;
  name?: string | null;
  ownerId: string;
  updatedAt: string;
};

/** The support channel the link opens: the person's own, else their most recently active one. */
export function findSupportChannelId(
  channels: readonly ChannelSummary[],
  userId: string | undefined
): string | undefined {
  if (!userId) return undefined;

  const supportChannels = channels.filter((channel) =>
    SUPPORT_CHANNEL_NAME_PREFIXES.some((prefix) =>
      channel.name?.startsWith(prefix)
    )
  );
  const own = supportChannels.find((channel) => channel.ownerId === userId);
  if (own) return own.id;

  return supportChannels.reduce<ChannelSummary | undefined>(
    (latest, channel) =>
      !latest || Date.parse(channel.updatedAt) > Date.parse(latest.updatedAt)
        ? channel
        : latest,
    undefined
  )?.id;
}
