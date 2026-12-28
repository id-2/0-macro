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
