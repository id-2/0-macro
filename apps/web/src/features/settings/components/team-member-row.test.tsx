import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

vi.mock('@core/component/UserIcon', () => ({ UserIcon: () => null }));
vi.mock('@core/component/AgentTag', () => ({ AgentTag: () => null }));

const { TeamMemberDetails } = await import('./team-member-details');
const { TeamMemberRow } = await import('./team-member-row');

beforeEach(() => setInterfaceLanguage('en'));
afterEach(() => {
  cleanup();
  setInterfaceLanguage(DEFAULT_LANGUAGE);
});

const row = (props: Partial<Parameters<typeof TeamMemberRow>[0]>) => (
  <TeamMemberRow
    userId="macro|sam@test.com"
    name="Sam"
    isCurrentUser={false}
    isAgent={false}
    summary="Member"
    {...props}
  />
);

it('says in words whether someone is online or was never seen', () => {
  render(() => (
    <>
      {row({ presence: { online: true } })}
      {row({ presence: { online: false } })}
      {row({ presence: { online: false, lastSeenAt: '2026-12-01T10:00:00Z' } })}
    </>
  ));
  expect(screen.getByText('Online')).toBeTruthy();
  expect(screen.getByText('Not seen online yet')).toBeTruthy();
  expect(screen.getByText(/^Last seen Dec 1, 2026/)).toBeTruthy();
});

it('says nothing about presence while it is unknown', () => {
  render(() => row({}));
  expect(screen.queryByText(/online|seen/i)).toBeNull();
});

it('opens to what the person used', () => {
  const onMessage = vi.fn();
  render(() =>
    row({
      details: () => (
        <TeamMemberDetails
          onMessage={onMessage}
          stats={{
            status: 'ready',
            since: '2026-12-01T12:00:00Z',
            usage: {
              userId: 'macro|sam@test.com',
              inputTokens: 1_200_000,
              outputTokens: 300_000,
              cachedTokens: 5_000,
              agentSessions: 7,
              routineRuns: 0,
              disk: { usedBytes: 5e9, quotaBytes: 1e12, complete: false },
              connectedModels: ['claude', 'cursor'],
            },
          }}
        />
      ),
    })
  );
  const toggle = screen.getByRole('button', { name: 'Details: Sam' });
  expect(toggle.getAttribute('aria-expanded')).toBe('false');
  expect(screen.queryByText('Tokens')).toBeNull();

  fireEvent.click(toggle);
  expect(toggle.getAttribute('aria-expanded')).toBe('true');
  expect(screen.getByText('1.5M')).toBeTruthy();
  expect(screen.getByText('at least 5 GB of 1 TB')).toBeTruthy();
  expect(screen.getByText('Claude, Cursor')).toBeTruthy();

  fireEvent.click(screen.getByRole('button', { name: 'Send a message' }));
  expect(onMessage).toHaveBeenCalledOnce();
});

it("doesn't show someone else's statistics to a member", () => {
  render(() => <TeamMemberDetails stats={{ status: 'private' }} />);
  expect(screen.getByText(/visible to the person and to team/)).toBeTruthy();
  expect(screen.queryByText('Tokens')).toBeNull();
});

it('offers to load failed statistics again', () => {
  const retry = vi.fn();
  render(() => <TeamMemberDetails stats={{ status: 'error', retry }} />);
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
  expect(retry).toHaveBeenCalledOnce();
});
