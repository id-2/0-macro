import { interfaceLanguageReady, setInterfaceLanguage } from '@app/lib/i18n';
import {
  cleanup,
  fireEvent,
  screen,
  waitFor,
  within,
} from '@solidjs/testing-library';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createFakeExtensionsService } from '../tests/fake-source';
import { AGENT_GRAPH_ID, installState } from '../tests/fixtures';
import { renderSurface } from '../tests/render-surface';

// The desktop view; the mobile view has its own entry branch.
vi.mock('@core/mobile/isTouchDevice', () => ({ isTouchDevice: () => false }));
// No Posthog provider in tests: flagged surfaces stay off.
vi.mock('@app/lib/analytics/posthog', () => ({
  useFeatureFlag: () => () => ({
    enabled: false,
    loading: false,
    payload: undefined,
  }),
}));
vi.mock('@queries/extensions/effective-set', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  useExtensionEffectiveSetQuery: () => ({ data: undefined }),
}));

beforeEach(() => {
  setInterfaceLanguage('en');
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    }
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const NAME = 'Граф агентов';

it('opens the Guide with a native scenario and honest gaps in the matrix', async () => {
  await interfaceLanguageReady();
  const service = createFakeExtensionsService();
  const { packageId } = renderSurface(service, { tab: 'guide' });
  expect(screen.getByRole('heading', { name: 'Plugin Guide' })).toBeTruthy();
  expect(screen.getByText('rox.chat-styling / style-preview')).toBeTruthy();
  const matrix = screen.getByRole('table', { name: 'Extension surfaces' });
  expect(within(matrix).getByText('handler_missing')).toBeTruthy();
  expect(within(matrix).getAllByText('unsupported').length).toBeGreaterThan(0);
  fireEvent.click(screen.getByRole('button', { name: 'Open package card' }));
  expect(packageId()).toBe('rox.chat-styling');
});

function tiles() {
  return screen.queryAllByTestId('extension-tile');
}

async function searchFor(text: string) {
  const box = screen.getByRole('searchbox', { name: 'Search extensions' });
  fireEvent.input(box, { target: { value: text } });
  // The query goes to the service after the 250 ms pause.
  await waitFor(() => expect(tiles()).toHaveLength(1));
}

function profileRadio(name: 'Personal' | 'Team') {
  return screen.getByRole('radio', { name: new RegExp(name) });
}

function permissionRow(capability: string) {
  const row = document.querySelector(`[data-capability="${capability}"]`);
  if (!(row instanceof HTMLElement)) throw new Error(`no row ${capability}`);
  return row;
}

describe('Extensions: the owner scenario «Граф агентов»', () => {
  it('finds it in Russian, reviews permissions, installs into the chosen profile, and the other profile shows it off', async () => {
    const service = createFakeExtensionsService();
    renderSurface(service);

    // Two packages before searching.
    expect(tiles()).toHaveLength(2);
    await searchFor('граф');
    const tile = tiles()[0]!;
    expect(within(tile).getByRole('link', { name: NAME })).toBeTruthy();

    // Open the card from the tile's title link.
    fireEvent.click(within(tile).getByRole('link', { name: NAME }));
    const heading = await screen.findByRole('heading', {
      level: 1,
      name: NAME,
    });
    expect(heading).toBeTruthy();

    // Permissions: right, scope, reason, status; nothing granted yet.
    const sessions = permissionRow('agent_sessions.read');
    expect(within(sessions).getByText('Чтение сессий агентов')).toBeTruthy();
    expect(
      within(sessions).getByText('Why: Читает сессии, чтобы построить граф')
    ).toBeTruthy();
    expect(within(sessions).getByText('Required')).toBeTruthy();
    expect(within(sessions).getByText('Not granted')).toBeTruthy();

    // Choose the Team profile, then install.
    fireEvent.click(profileRadio('Team'));
    fireEvent.click(
      await screen.findByRole('button', { name: `Install ${NAME}` })
    );
    await screen.findByText(`Install ${NAME} in profile Team`);
    const confirm = await screen.findByRole('button', { name: 'Install' });
    // A widening plan: confirm stays off until the person consents.
    expect(confirm).toHaveProperty('disabled', true);
    expect(service.calls.consent).toHaveLength(0);
    fireEvent.click(
      screen.getByRole('checkbox', {
        name: 'I allow these permissions in profile Team',
      })
    );
    expect(confirm).toHaveProperty('disabled', false);
    fireEvent.click(confirm);

    await screen.findByText(`${NAME} is installed`);
    expect(service.calls.consent).toHaveLength(1);
    expect(service.calls.consent[0]?.digest).toBe(
      service.calls.apply[0]?.digest
    );
    expect(service.stateOf('p-team', AGENT_GRAPH_ID)?.enabled).toBe(true);
    expect(service.stateOf('p-personal', AGENT_GRAPH_ID)).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Close' }));

    // In Team the card is active and the permission granted.
    await waitFor(() =>
      expect(
        within(permissionRow('agent_sessions.read')).getByText('Granted')
      ).toBeTruthy()
    );
    expect(screen.getByText('Active')).toBeTruthy();

    // Another profile shows it off: not installed, Install offered again.
    fireEvent.click(profileRadio('Personal'));
    await screen.findByRole('button', { name: `Install ${NAME}` });
    expect(screen.queryByText('Active')).toBeNull();
    expect(
      within(permissionRow('agent_sessions.read')).getByText('Not granted')
    ).toBeTruthy();
  });

  it('revokes a permission, turns the extension off, and rolls back', async () => {
    const service = createFakeExtensionsService({
      'p-team': {
        [AGENT_GRAPH_ID]: installState({
          previousVersion: '1.1.0',
          canRollback: true,
        }),
      },
    });
    renderSurface(service, {
      tab: 'installed',
      packageId: AGENT_GRAPH_ID,
      search: { profile: 'p-team' },
    });
    await screen.findByRole('heading', { level: 1, name: NAME });

    // Revoke asks first, then applies at once with an operation id.
    fireEvent.click(
      screen.getByRole('button', {
        name: `Revoke “Чтение задач” from ${NAME}`,
      })
    );
    await screen.findByText('Revoke this permission?');
    fireEvent.click(screen.getByRole('button', { name: 'Revoke' }));
    await screen.findByText('Permission revoked. New requests are refused.');
    expect(service.calls.revoke).toEqual([
      {
        profileId: 'p-team',
        packageId: AGENT_GRAPH_ID,
        capabilities: ['tasks.read'],
        operationId: 'op-1',
      },
    ]);
    expect(
      within(permissionRow('tasks.read')).getByText('Revoked')
    ).toBeTruthy();
    expect(
      within(permissionRow('agent_sessions.read')).getByText('Granted')
    ).toBeTruthy();

    // Turn off: no consent needed; the switch moves only after apply.
    const toggle = screen.getByRole('switch', {
      name: `${NAME} is on in this profile`,
    });
    expect(toggle).toHaveProperty('checked', true);
    fireEvent.click(toggle);
    await screen.findByText(`Turn off ${NAME} in profile Team`);
    expect(screen.queryByRole('checkbox')).toBeNull();
    fireEvent.click(await screen.findByRole('button', { name: 'Turn off' }));
    await screen.findByText(`${NAME} is off. It no longer receives events.`);
    expect(service.calls.consent).toHaveLength(0);
    expect(service.stateOf('p-team', AGENT_GRAPH_ID)?.enabled).toBe(false);
    fireEvent.click(screen.getByRole('button', { name: 'Close' }));
    await waitFor(() => expect(screen.getByText('Off')).toBeTruthy());

    // Roll back to the previous release kept in the build.
    fireEvent.click(screen.getByRole('button', { name: 'Roll back to 1.1.0' }));
    await screen.findByText(`Restore the previous version of ${NAME}`);
    fireEvent.click(await screen.findByRole('button', { name: 'Restore' }));
    await screen.findByText(`${NAME} is back on version 1.1.0`);
    expect(service.stateOf('p-team', AGENT_GRAPH_ID)?.activeVersion).toBe(
      '1.1.0'
    );
    fireEvent.click(screen.getByRole('button', { name: 'Close' }));
    await waitFor(() =>
      expect(screen.queryByRole('button', { name: /Roll back to/ })).toBeNull()
    );
  });

  it('never applies a widening plan without consent, even with Enter', async () => {
    const service = createFakeExtensionsService();
    renderSurface(service, { packageId: AGENT_GRAPH_ID });
    fireEvent.click(
      await screen.findByRole('button', { name: `Install ${NAME}` })
    );
    const confirm = await screen.findByRole('button', { name: 'Install' });
    fireEvent.keyDown(confirm, { key: 'Enter' });
    fireEvent.click(confirm);
    expect(service.calls.apply).toHaveLength(0);
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    await waitFor(() =>
      expect(screen.queryByRole('button', { name: 'Install' })).toBeNull()
    );
    expect(service.stateOf('p-personal', AGENT_GRAPH_ID)).toBeNull();
  });

  it('shows an unknown result when the answer is lost, then checks status', async () => {
    const service = createFakeExtensionsService();
    renderSurface(service, { packageId: AGENT_GRAPH_ID });
    service.loseNextApplyAnswer();
    fireEvent.click(
      await screen.findByRole('button', { name: `Install ${NAME}` })
    );
    fireEvent.click(
      await screen.findByRole('checkbox', {
        name: 'I allow these permissions in profile Personal',
      })
    );
    fireEvent.click(screen.getByRole('button', { name: 'Install' }));
    await screen.findByText(
      'The result is unknown. The service did not answer.'
    );
    // One apply, no silent retry.
    expect(service.calls.apply).toHaveLength(1);
    fireEvent.click(screen.getByRole('button', { name: 'Check status' }));
    await screen.findByText(`${NAME} is installed`);
    expect(service.calls.apply).toHaveLength(1);
  });

  it('keeps the chosen profile in the URL', async () => {
    const service = createFakeExtensionsService();
    const view = renderSurface(service);
    fireEvent.click(profileRadio('Team'));
    expect(view.search().profile).toBe('p-team');
  });

  it('renders the 3 editorial collections in Russian without inflating tile count and filters on click', async () => {
    setInterfaceLanguage('ru');
    await interfaceLanguageReady(5_000);

    const service = createFakeExtensionsService();
    renderSurface(service);

    expect(tiles()).toHaveLength(2);
    const agentsChip = screen.getByRole('button', {
      name: 'Работа с агентами',
    });
    const docsChip = screen.getByRole('button', {
      name: 'Документы и задачи',
    });
    const devChip = screen.getByRole('button', {
      name: 'Разработка и диагностика',
    });
    expect(agentsChip).toBeTruthy();
    expect(docsChip).toBeTruthy();
    expect(devChip).toBeTruthy();

    fireEvent.click(agentsChip);
    expect(tiles()).toHaveLength(1);
    expect(within(tiles()[0]!).getByRole('link', { name: NAME })).toBeTruthy();

    fireEvent.click(docsChip);
    expect(tiles()).toHaveLength(1);
    expect(
      within(tiles()[0]!).getByRole('link', { name: 'Поиск по документам' })
    ).toBeTruthy();

    fireEvent.click(docsChip);
    expect(tiles()).toHaveLength(2);
  });
});
