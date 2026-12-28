import {
  DEFAULT_LANGUAGE,
  Language,
  setInterfaceLanguage,
} from '@app/lib/i18n';
import { createRoot } from 'solid-js';
import { afterAll, beforeAll, expect, it, vi } from 'vitest';
import { normalizeDockOrder } from './mobile-dock-order';
import { MOBILE_DOCK_VIEWS, useMobileDockViews } from './mobile-dock-views';

beforeAll(() => setInterfaceLanguage(Language.en));
afterAll(() => setInterfaceLanguage(DEFAULT_LANGUAGE));

const mocks = vi.hoisted(() => ({ teamQuery: vi.fn() }));

// Every flag reads off and unanswered, as in a build PostHog never answers.
vi.mock('@app/lib/analytics/posthog', () => ({
  useFeatureFlag: () => () => ({ enabled: false, loading: true }),
}));
// Glyphs only: the entity catalog behind the real module is not under test.
vi.mock('@core/component/EntityIcon', () => ({
  getIconConfig: () => ({ icon: () => null }),
}));
// Customers asks for the team by itself, which its own tests cover.
vi.mock('@app/features/crm/customers-entry', () => ({
  useCustomersEntry: () => () => false,
}));
vi.mock('@queries/team/teams', () => ({
  useCurrentTeamQuery: mocks.teamQuery,
}));

it('offers Passwords in the dock while every flag is off and unanswered, without asking for the team', () => {
  const ids = createRoot((dispose) => {
    const views = useMobileDockViews();
    const dock = views().map((view) => view.id);
    dispose();
    return dock;
  });

  expect(ids).toContain('passwords');
  expect(ids).not.toContain('reviews');
  expect(ids).not.toContain('external');
  expect(mocks.teamQuery).not.toHaveBeenCalled();
});

it('adds Passwords to a dock order saved before it existed and keeps that order', () => {
  const order = normalizeDockOrder(
    ['tasks', 'home', 'mail'],
    MOBILE_DOCK_VIEWS.map((view) => view.id)
  );

  expect(order.slice(0, 3)).toEqual(['tasks', 'home', 'mail']);
  expect(order).toContain('passwords');
});
