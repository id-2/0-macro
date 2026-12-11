import { setInterfaceLanguage } from '@app/lib/i18n';
import { cleanup, render, screen } from '@solidjs/testing-library';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { VaultBlockedState } from '../components/vault-blocked-state';

// The interface starts in Russian; these tests assert the English copy.
setInterfaceLanguage('en');

afterEach(cleanup);

it('tells an account without a team how to start, with a create action and team settings', async () => {
  const onCreateTeam = vi.fn();
  const onOpenTeamSettings = vi.fn();
  render(() => (
    <VaultBlockedState
      reason="noTeam"
      onRetry={vi.fn()}
      onCreateTeam={onCreateTeam}
      onOpenTeamSettings={onOpenTeamSettings}
    />
  ));

  expect(
    screen.getByRole('heading', { name: 'Passwords is for teams' })
  ).toBeTruthy();
  expect(
    screen.getByText(
      'Passwords keeps the logins of a team in one shared vault. To start, create a team or accept an invitation in team settings.'
    )
  ).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Retry' })).toBeNull();

  const user = userEvent.setup();
  await user.click(screen.getByRole('button', { name: 'Create a team' }));
  expect(onCreateTeam).toHaveBeenCalledOnce();
  expect(onOpenTeamSettings).not.toHaveBeenCalled();

  await user.click(screen.getByRole('button', { name: 'Open team settings' }));
  expect(onOpenTeamSettings).toHaveBeenCalledOnce();
});

it('sends an account without a team to team settings when the host cannot create a team in place', async () => {
  const onOpenTeamSettings = vi.fn();
  render(() => (
    <VaultBlockedState
      reason="noTeam"
      onOpenTeamSettings={onOpenTeamSettings}
    />
  ));

  expect(screen.queryByRole('button', { name: 'Create a team' })).toBeNull();
  await userEvent
    .setup()
    .click(screen.getByRole('button', { name: 'Open team settings' }));
  expect(onOpenTeamSettings).toHaveBeenCalledOnce();
});

it.each([
  ['noVault', 'No vault to open'],
  ['providerUnavailable', 'Passwords storage is unavailable'],
  ['unreachable', "Can't reach Rox. Check your connection."],
  ['failed', 'Could not load Passwords'],
] as const)(
  'gives the %s state its own title and a retry',
  async (reason, title) => {
    const onRetry = vi.fn();
    render(() => <VaultBlockedState reason={reason} onRetry={onRetry} />);

    expect(screen.getByRole('heading', { name: title })).toBeTruthy();

    await userEvent
      .setup()
      .click(screen.getByRole('button', { name: 'Retry' }));
    expect(onRetry).toHaveBeenCalledOnce();
  }
);

it('describes a refused viewer without saying whether a vault exists', () => {
  render(() => <VaultBlockedState reason="noVault" onRetry={vi.fn()} />);

  expect(
    screen.getByText(
      'Passwords has no vault that this account can open. If you expect access, ask a team admin, then try again.'
    )
  ).toBeTruthy();
});

it('offers team settings beside the retry only to a refused viewer', () => {
  for (const reason of [
    'providerUnavailable',
    'unreachable',
    'failed',
  ] as const) {
    render(() => (
      <VaultBlockedState
        reason={reason}
        onRetry={vi.fn()}
        onCreateTeam={vi.fn()}
        onOpenTeamSettings={vi.fn()}
      />
    ));
    expect(
      screen.queryByRole('button', { name: 'Open team settings' })
    ).toBeNull();
    expect(screen.queryByRole('button', { name: 'Create a team' })).toBeNull();
    cleanup();
  }

  render(() => (
    <VaultBlockedState
      reason="noVault"
      onRetry={vi.fn()}
      onCreateTeam={vi.fn()}
      onOpenTeamSettings={vi.fn()}
    />
  ));
  expect(
    screen.getByRole('button', { name: 'Open team settings' })
  ).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Retry' })).toBeTruthy();
  // A team exists for this viewer, so creating another is not offered.
  expect(screen.queryByRole('button', { name: 'Create a team' })).toBeNull();
});

it('shows no action the host does not handle', () => {
  render(() => <VaultBlockedState reason="noVault" />);

  expect(
    screen.getByRole('heading', { name: 'No vault to open' })
  ).toBeTruthy();
  expect(screen.queryByRole('button')).toBeNull();
});
