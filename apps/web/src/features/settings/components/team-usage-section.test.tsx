import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import type { AiUsageSnapshot } from '@service-auth/ai-billing-types';
import type { TeamUsage } from '@service-auth/generated/schemas/teamUsage';
import { cleanup, render, screen } from '@solidjs/testing-library';
import { afterEach, beforeEach, expect, it } from 'vitest';
import { TeamUsageSection } from './team-usage-section';

beforeEach(() => setInterfaceLanguage('en'));
afterEach(() => {
  cleanup();
  setInterfaceLanguage(DEFAULT_LANGUAGE);
});

const usage: TeamUsage = {
  since: '2026-12-01T12:00:00Z',
  until: '2026-12-31T12:00:00Z',
  wholeTeam: true,
  members: [
    {
      userId: 'macro|sam@test.com',
      inputTokens: 900,
      outputTokens: 50,
      cachedTokens: 0,
      agentSessions: 3,
      routineRuns: 2,
      connectedModels: ['codex'],
    },
  ],
};

const billing = {
  unlimited: false,
  used_cents: 25,
  included_cents: 100,
  credit_balance_cents: 1250,
  period_end: '2027-01-15T12:00:00Z',
} as AiUsageSnapshot;

const section = (plan: AiUsageSnapshot | null | undefined) => (
  <TeamUsageSection
    usage={usage}
    failed={false}
    onRetry={() => {}}
    billing={plan}
  />
);

it('shows the shared allowance and balance beside what the team used', () => {
  render(() => section(billing));
  expect(screen.getByText('25%')).toBeTruthy();
  expect(screen.getByText('Resets January 15')).toBeTruthy();
  expect(screen.getByText('$12.50')).toBeTruthy();
  expect(screen.getByText('950')).toBeTruthy();
  expect(screen.getByText('1 of 1')).toBeTruthy();
});

it("doesn't pass a personal plan off as the team's", () => {
  render(() => section(null));
  expect(screen.getByText('The team has no shared plan')).toBeTruthy();
  expect(screen.queryByText('Credit balance')).toBeNull();
});
