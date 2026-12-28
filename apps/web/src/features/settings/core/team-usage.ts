import type { MemberDisk } from '@service-auth/generated/schemas/memberDisk';
import type { MemberUsage } from '@service-auth/generated/schemas/memberUsage';

export type UsageFigures = Pick<
  MemberUsage,
  | 'inputTokens'
  | 'outputTokens'
  | 'cachedTokens'
  | 'agentSessions'
  | 'routineRuns'
> & { disk?: MemberDisk | null };

export type TeamUsageTotals = UsageFigures & {
  /** How many people connected a model account of their own. */
  peopleWithModels: number;
  people: number;
};

function addDisk(
  total: MemberDisk | undefined,
  disk: MemberDisk | null | undefined
): MemberDisk | undefined {
  if (!disk) return total;
  if (!total) return disk;
  return {
    usedBytes: total.usedBytes + disk.usedBytes,
    quotaBytes: total.quotaBytes + disk.quotaBytes,
    complete: total.complete && disk.complete,
  };
}

/**
 * Since when a person's AI usage is counted in a period that starts at
 * `since`: not before they joined the team. Undefined when it isn't recorded
 * that they did, so nothing is counted.
 */
export function usageCountedSince(
  since: string,
  member: Pick<MemberUsage, 'countedSince'>
): string | undefined {
  const joined = member.countedSince;
  if (!joined) return undefined;
  return new Date(joined) > new Date(since) ? joined : since;
}

/** Everyone's disk space together. */
export const totalDisk = (disks: readonly (MemberDisk | null | undefined)[]) =>
  disks.reduce<MemberDisk | undefined>(addDisk, undefined);

/** What everyone listed used together. */
export function teamUsageTotals(
  members: readonly MemberUsage[]
): TeamUsageTotals {
  const total: TeamUsageTotals = {
    inputTokens: 0,
    outputTokens: 0,
    cachedTokens: 0,
    agentSessions: 0,
    routineRuns: 0,
    peopleWithModels: 0,
    people: members.length,
  };
  let disk: MemberDisk | undefined;
  for (const member of members) {
    total.inputTokens += member.inputTokens;
    total.outputTokens += member.outputTokens;
    total.cachedTokens += member.cachedTokens;
    total.agentSessions += member.agentSessions;
    total.routineRuns += member.routineRuns;
    if (member.connectedModels.length > 0) total.peopleWithModels += 1;
    disk = addDisk(disk, member.disk);
  }
  return { ...total, disk };
}
