import type { MemberUsage } from '@service-auth/generated/schemas/memberUsage';
import type { TeamUsage } from '@service-auth/generated/schemas/teamUsage';

export type MemberPresence = { online: boolean; lastSeenAt?: string | null };

export type PresenceState =
  | { kind: 'online' }
  | { kind: 'neverSeen' }
  | { kind: 'lastSeen'; at: Date };

export function presenceState(presence: MemberPresence): PresenceState {
  if (presence.online) return { kind: 'online' };
  if (!presence.lastSeenAt) return { kind: 'neverSeen' };
  return { kind: 'lastSeen', at: new Date(presence.lastSeenAt) };
}

/** What the viewer may know of a member's statistics. */
export type MemberStats =
  | { status: 'loading' }
  | { status: 'error'; retry: () => void }
  /** The viewer is neither this person nor a team admin. */
  | { status: 'private' }
  | { status: 'ready'; since: string; usage: MemberUsage };

export function memberStats(args: {
  memberId: string;
  viewerId: string | undefined;
  viewerIsAdmin: boolean;
  usage: TeamUsage | undefined;
  failed: boolean;
  retry: () => void;
}): MemberStats {
  const { memberId, usage } = args;
  if (memberId !== args.viewerId && !args.viewerIsAdmin)
    return { status: 'private' };
  if (!usage)
    return args.failed
      ? { status: 'error', retry: args.retry }
      : { status: 'loading' };
  const own = usage.members.find(({ userId }) => userId === memberId);
  return own
    ? { status: 'ready', since: usage.since, usage: own }
    : { status: 'private' };
}
