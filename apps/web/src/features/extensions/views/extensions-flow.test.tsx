import type { EffectiveSet } from '@app/lib/extension-host/core/types';
import { interfaceLanguageReady, setInterfaceLanguage } from '@app/lib/i18n';
import { mapEffectiveSetDto } from '@queries/extensions/effective-set';
import {
  cleanup,
  fireEvent,
  screen,
  waitFor,
  within,
} from '@solidjs/testing-library';
import { ok } from 'neverthrow';
import {
  afterEach,
  beforeEach,
  describe,
  expect,
  it,
  onTestFinished,
  vi,
} from 'vitest';
import { createFakeExtensionsService } from '../tests/fake-source';
import { AGENT_GRAPH_ID, DOC_SEARCH_ID, installState } from '../tests/fixtures';
import { renderSurface } from '../tests/render-surface';

let surfacesFlagEnabled = false;
let effectiveSetFixture: EffectiveSet | undefined;

// The desktop view; the mobile view has its own entry branch.
vi.mock('@core/mobile/isTouchDevice', () => ({ isTouchDevice: () => false }));
// No Posthog provider in tests: flagged surfaces stay off unless a test enables them.
vi.mock('@app/lib/analytics/posthog', () => ({
  useFeatureFlag: () => () => ({
    enabled: surfacesFlagEnabled,
    payload: undefined,
    loading: false,
  }),
}));
vi.mock('@queries/extensions/effective-set', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  useExtensionEffectiveSetQuery: () => ({ data: effectiveSetFixture }),
}));

beforeEach(() => {
  surfacesFlagEnabled = false;
  effectiveSetFixture = undefined;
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

  it('offers the pack member that is missing, even after a search hid the installed one', async () => {
    const service = createFakeExtensionsService({
      'p-personal': { [AGENT_GRAPH_ID]: installState() },
    });
    service.source.packs = async () =>
      ok([
        {
          id: 'pack.work',
          name: 'Work pack',
          description: 'Both packages',
          packages: [AGENT_GRAPH_ID, DOC_SEARCH_ID],
          names: { [AGENT_GRAPH_ID]: NAME, [DOC_SEARCH_ID]: 'Doc search' },
        },
      ]);
    renderSurface(service, { tab: 'profiles', search: { q: 'nothing' } });

    await screen.findByText(`${NAME}: installed`);
    expect(
      screen.getByRole('button', { name: /Install .*Doc search/ })
    ).toBeTruthy();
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

  it('hides TemporaryBadge when enableExtensionSurfacesV2 returns { enabled: false } and shows it when enabled', async () => {
    const expiresAt = new Date(Date.now() + 15 * 60_000).toISOString();
    effectiveSetFixture = mapEffectiveSetDto('u-1', {
      identity: { userId: 'u-1', teamId: null, profileId: 'p-team' },
      packages: [
        {
          id: AGENT_GRAPH_ID,
          version: '1.2.0',
          installId: 'inst-1',
          profileId: 'p-team',
          grantedCapabilities: ['tasks.read'],
          expiresAt,
          enabledByAgent: true,
        },
      ],
      slotHolders: {},
    });

    const service = createFakeExtensionsService({
      'p-team': {
        [AGENT_GRAPH_ID]: installState(),
      },
    });

    surfacesFlagEnabled = false;
    renderSurface(service, {
      tab: 'installed',
      packageId: AGENT_GRAPH_ID,
      search: { profile: 'p-team' },
    });
    await screen.findByRole('heading', { level: 1, name: NAME });
    expect(screen.queryByTestId('temporary-enable')).toBeNull();
    cleanup();

    surfacesFlagEnabled = true;
    renderSurface(service, {
      tab: 'installed',
      packageId: AGENT_GRAPH_ID,
      search: { profile: 'p-team' },
    });
    await screen.findByRole('heading', { level: 1, name: NAME });
    const badge = await screen.findByTestId('temporary-enable');
    expect(badge.textContent).toContain('enabled by an agent');
    expect(
      within(badge).getByRole('button', { name: 'Keep enabled' })
    ).toBeTruthy();
  });

  function setClipboard(clipboard: Pick<Clipboard, 'writeText'> | undefined) {
    const descriptor = Object.getOwnPropertyDescriptor(navigator, 'clipboard');
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: clipboard,
    });
    onTestFinished(() => {
      if (descriptor) {
        Object.defineProperty(navigator, 'clipboard', descriptor);
      } else {
        Reflect.deleteProperty(navigator, 'clipboard');
      }
    });
  }

  const guideEffectiveSet = {
    identity: { userId: 'u-1', teamId: null, profileId: 'p-team' },
    packages: [
      {
        id: AGENT_GRAPH_ID,
        version: '1.2.0',
        installId: 'inst-1',
        profileId: 'p-team',
        grantedCapabilities: ['tasks.read'],
      },
    ],
    slotHolders: {
      'chat-code-block': `${AGENT_GRAPH_ID}/sql-renderer`,
    },
  };

  it('gates the 7-tab Plugin Guide behind enableExtensionSurfacesV2 and copies the agent catalog report', async () => {
    const writeText = vi
      .fn<Clipboard['writeText']>()
      .mockResolvedValue(undefined);
    setClipboard({ writeText });
    effectiveSetFixture = mapEffectiveSetDto('u-1', guideEffectiveSet);

    const service = createFakeExtensionsService();

    // Flag off: tab absent and direct URL / tab='guide' falls back to browse.
    surfacesFlagEnabled = false;
    renderSurface(service, { tab: 'guide' });
    expect(screen.queryByRole('radio', { name: 'Plugin Guide' })).toBeNull();
    expect(screen.queryByTestId('plugin-guide')).toBeNull();
    expect(tiles()).toHaveLength(2);
    cleanup();

    // Flag on: 7-tab Plugin Guide renders and Copy for agent copies the canonical payload.
    surfacesFlagEnabled = true;
    renderSurface(service, { tab: 'guide' });
    const guide = await screen.findByTestId('plugin-guide');
    for (const label of [
      'Contributions',
      'UI Slots',
      'Capabilities',
      'Transforms',
      'Events & Hooks',
      'Safe Mode',
      'Live Holders',
    ]) {
      expect(within(guide).getByRole('radio', { name: label })).toBeTruthy();
    }

    fireEvent.click(within(guide).getByRole('radio', { name: 'Live Holders' }));
    await waitFor(() =>
      expect(
        within(guide).getByText(`${AGENT_GRAPH_ID}/sql-renderer`)
      ).toBeTruthy()
    );

    fireEvent.click(within(guide).getByTestId('copy-surfaces-for-agent'));
    await waitFor(() => expect(writeText).toHaveBeenCalledOnce());
    const copiedJson = JSON.parse(writeText.mock.calls[0]?.[0] as string) as {
      catalog: { slots: unknown[]; contributionKinds: unknown[] };
      slotHolders: Record<string, string>;
      enabledPackages: string[];
      safeMode: boolean;
    };
    expect(copiedJson.catalog.slots).toHaveLength(27);
    expect(copiedJson.catalog.contributionKinds).toHaveLength(20);
    expect(copiedJson.slotHolders['chat-code-block']).toBe(
      `${AGENT_GRAPH_ID}/sql-renderer`
    );
    expect(copiedJson.enabledPackages).toEqual([AGENT_GRAPH_ID]);
    expect(copiedJson.safeMode).toBe(false);
  });

  it('reports a failed Plugin Guide copy when Clipboard is unavailable', async () => {
    setClipboard(undefined);
    surfacesFlagEnabled = true;
    renderSurface(createFakeExtensionsService(), { tab: 'guide' });
    const guide = within(await screen.findByTestId('plugin-guide'));

    fireEvent.click(guide.getByRole('button', { name: 'Copy for agent' }));

    expect(guide.getByRole('button', { name: 'Copy for agent' })).toBeTruthy();
    expect(guide.getByRole('status').textContent).toBe(
      'Could not copy the report. Try again.'
    );
  });

  it('announces Plugin Guide denial, then copies the safe-mode report on retry', async () => {
    const retry = Promise.withResolvers<void>();
    const writeText = vi
      .fn<Clipboard['writeText']>()
      .mockRejectedValueOnce(
        new DOMException('Private details', 'NotAllowedError')
      )
      .mockReturnValueOnce(retry.promise);
    setClipboard({ writeText });
    surfacesFlagEnabled = true;
    effectiveSetFixture = mapEffectiveSetDto('u-1', {
      // Even stale package and slot entries must stay out of the report.
      ...guideEffectiveSet,
      safeMode: {
        reason: 'manual',
        suspects: [AGENT_GRAPH_ID],
        enteredAt: '2026-12-21T00:00:00Z',
      },
    });
    renderSurface(createFakeExtensionsService(), { tab: 'guide' });
    const guide = within(await screen.findByTestId('plugin-guide'));
    const button = guide.getByRole('button', { name: 'Copy for agent' });

    fireEvent.click(button);
    await waitFor(() =>
      expect(guide.getByRole('status').textContent).toBe(
        'Could not copy the report. Try again.'
      )
    );

    fireEvent.click(button);
    expect(writeText).toHaveBeenCalledTimes(2);
    expect(button.getAttribute('aria-busy')).toBe('true');
    expect(guide.getByRole('status').textContent).toBe('');
    retry.resolve();
    await waitFor(() =>
      expect(guide.getByRole('status').textContent).toBe('Copied for agent')
    );
    expect(JSON.parse(writeText.mock.calls[1]![0])).toEqual({
      catalog: expect.objectContaining({
        slots: expect.any(Array),
        contributionKinds: expect.any(Array),
      }),
      slotHolders: {},
      enabledPackages: [],
      safeMode: true,
    });
  });
});
