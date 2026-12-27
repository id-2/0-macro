import { createRoot } from 'solid-js';
import { expect, it, vi } from 'vitest';
import { visibleNavItems } from './nav-items';
import { useNavItemGates } from './use-nav-item-gates';

const mocks = vi.hoisted(() => ({ teamQuery: vi.fn() }));

// Every flag reads off and unanswered, as in a build PostHog never answers.
vi.mock('@app/lib/analytics/posthog', () => ({
  useFeatureFlag: () => () => ({ enabled: false, loading: true }),
}));
// Customers asks for the team itself; this test is about Passwords.
vi.mock('@app/features/crm/customers-entry', () => ({
  useCustomersEntry: () => () => false,
}));
vi.mock('@app/features/activity/use-activity-feed-flag', () => ({
  useActivityFeedFlag: () => () => false,
}));
vi.mock(
  '@app/features/notifications-inbox/use-unified-notifications-flag',
  () => ({ useUnifiedNotificationsFlag: () => () => false })
);
vi.mock('@app/features/suggestions/use-suggestions-flag', () => ({
  useSuggestionsFlag: () => () => false,
}));
vi.mock('@queries/team/teams', () => ({
  useCurrentTeamQuery: mocks.teamQuery,
}));
vi.mock('./use-sidebar-prefs', async (importOriginal) => {
  const actual = await importOriginal<typeof import('./use-sidebar-prefs')>();
  return {
    ...actual,
    useSidebarPrefs: () => ({
      prefs: () => ({
        hidden: new Set<string>(actual.DEFAULT_HIDDEN_IDS),
        order: [],
      }),
    }),
  };
});

it('puts Passwords on the rail while every flag is off and unanswered, without asking for the team', () => {
  const ids = createRoot((dispose) => {
    const gates = useNavItemGates();
    const rail = visibleNavItems(gates()).map((item) => item.id);
    dispose();
    return rail;
  });

  expect(ids).toContain('passwords');
  expect(mocks.teamQuery).not.toHaveBeenCalled();
});
