import { setInterfaceLanguage } from '@app/lib/i18n';
import { cleanup, render, screen } from '@solidjs/testing-library';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { VaultBlockedState } from '../components/vault-blocked-state';

// The interface starts in Russian; these tests assert the English copy.
setInterfaceLanguage('en');

afterEach(cleanup);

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
        onOpenTeamSettings={vi.fn()}
      />
    ));
    expect(
      screen.queryByRole('button', { name: 'Open team settings' })
    ).toBeNull();
    cleanup();
  }

  render(() => (
    <VaultBlockedState
      reason="noVault"
      onRetry={vi.fn()}
      onOpenTeamSettings={vi.fn()}
    />
  ));
  expect(
    screen.getByRole('button', { name: 'Open team settings' })
  ).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Retry' })).toBeTruthy();
});

it('shows no action the host does not handle', () => {
  render(() => <VaultBlockedState reason="noVault" />);

  expect(
    screen.getByRole('heading', { name: 'No vault to open' })
  ).toBeTruthy();
  expect(screen.queryByRole('button')).toBeNull();
});
