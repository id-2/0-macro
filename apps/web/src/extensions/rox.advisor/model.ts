// Data model and storage helpers for `rox.advisor`.

import type { Host } from '@rox-one/extension-sdk';

export type FindingSeverity = 'blocker' | 'concern' | 'note';

export type FindingStatus = 'open' | 'acked' | 'dismissed';

export type SeverityFilter = 'all' | FindingSeverity;

export interface AdvisorFinding {
  readonly id: string;
  readonly severity: FindingSeverity;
  readonly title: string;
  readonly location: string;
  readonly detail: string;
  readonly status: FindingStatus;
}

export const ADVISOR_STORAGE_KEY = 'advisor/findings';

export const DEFAULT_FINDINGS: readonly AdvisorFinding[] = [
  {
    id: 'adv-1',
    severity: 'blocker',
    title: 'Unchecked redirect target on login callback',
    location: 'src/auth/callback.ts:44',
    detail:
      'Validate next parameter against same-origin paths before redirecting.',
    status: 'open',
  },
  {
    id: 'adv-2',
    severity: 'concern',
    title: 'Retry loop omits jitter on backoff',
    location: 'src/http/retry.ts:71',
    detail: 'Add bounded jitter to prevent synchronized client bursts.',
    status: 'open',
  },
  {
    id: 'adv-3',
    severity: 'note',
    title: 'Helper can reuse shared parseDuration',
    location: 'src/metrics/format.ts:19',
    detail: 'Optional cleanup for consistency with reporting helpers.',
    status: 'open',
  },
];

export function filterFindings(
  findings: readonly AdvisorFinding[],
  filter: SeverityFilter
): AdvisorFinding[] {
  if (filter === 'all') return [...findings];
  return findings.filter((item) => item.severity === filter);
}

export function countOpenBlockers(findings: readonly AdvisorFinding[]): number {
  return findings.filter(
    (item) => item.severity === 'blocker' && item.status === 'open'
  ).length;
}

export async function loadFindings(host: Host): Promise<AdvisorFinding[]> {
  const stored = await host.storage.get<AdvisorFinding[]>(ADVISOR_STORAGE_KEY);
  return stored?.value && Array.isArray(stored.value)
    ? stored.value
    : [...DEFAULT_FINDINGS];
}

export async function saveFindings(
  host: Host,
  findings: readonly AdvisorFinding[]
): Promise<void> {
  await host.storage.set(ADVISOR_STORAGE_KEY, [...findings]);
}
