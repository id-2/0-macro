import type { TeamMemberPresence } from '@service-connection/generated/schemas/teamMemberPresence';

const seenAt = (member: TeamMemberPresence) =>
  member.lastSeenAt ? new Date(member.lastSeenAt).getTime() : 0;

/** People online first, then the others from the latest seen. */
export function byPresence(
  members: readonly TeamMemberPresence[]
): TeamMemberPresence[] {
  return [...members].sort(
    (a, b) =>
      Number(b.online) - Number(a.online) ||
      seenAt(b) - seenAt(a) ||
      a.userId.localeCompare(b.userId)
  );
}
