import { cleanup, render, screen } from '@solidjs/testing-library';
import type { ParentProps } from 'solid-js';
import { afterEach, expect, it, vi } from 'vitest';
import { TemporaryBadge } from './temporary-badge';

const featureFlag = vi.hoisted(() => ({
  enabled: false,
  loading: false,
  payload: undefined,
}));
vi.mock('@app/lib/analytics/posthog', () => ({
  useFeatureFlag: () => () => featureFlag,
}));
vi.mock('@app/lib/i18n', () => ({ t: (key: string) => key }));
vi.mock('@queries/extensions/effective-set', () => ({
  useExtensionEffectiveSetQuery: () => ({}),
  temporaryEnablesOf: () =>
    new Map([['rox.chat-styling', { expiresAt: new Date(0), byAgent: false }]]),
}));
vi.mock('@ui', () => ({
  Badge: (props: ParentProps) => <span>{props.children}</span>,
  Button: (props: ParentProps) => <button type="button">{props.children}</button>,
}));

afterEach(cleanup);

it('keeps a reported temporary enable hidden while the flag is off', () => {
  featureFlag.enabled = false;
  render(() => <TemporaryBadge packageId="rox.chat-styling" />);
  expect(screen.queryByTestId('temporary-enable')).toBeNull();
});

it('shows a reported temporary enable while the flag is on', () => {
  featureFlag.enabled = true;
  render(() => <TemporaryBadge packageId="rox.chat-styling" />);
  expect(screen.getByText('extensions.temporaryUntil')).toBeTruthy();
});
