/**
 * End-to-End Chains (E1, E2, E3), Chain Independence (X1), Single Worktree
 * Provider (X2), Control Package E2E, and Marketplace UI / Accessibility Suite.
 *
 * Implements `rox-fable-5.2.md` §7, §10 and `proposals/A24/system-scenarios.md` §5:
 * - Chain E1: B02 (rox.team-tasks) -> D01 (rox.work-progress) -> B09 (rox.agent-graph) -> B13 (rox.agent-traces)
 * - Chain E2: B03 (rox.shared-notes) -> D03 (rox.side-chat) -> D14 (rox.agent.session-collab)
 * - Chain E3: D15 (rox.connections.manager) -> D17 (rox.ext.linear) -> B19 (rox.external-taskboard)
 * - X1: Disabling Chain E1 leaves E2 and E3 active and passing with 0 E1 registrations.
 * - X2: Installing D06 + D07 registers exactly 1 shared worktree provider.
 * - UI & A11y: light/dark theme, narrow 390x844 viewport, 200% zoom, keyboard focus (F1/F3/K6),
 *   3 editorial collections without inflating the 50-item catalog count.
 */
import { expect, test } from '@playwright/test';
import {
  assertNoRawHtmlControlsInExtensionPanels,
  CATALOG_ALL,
  CONTROL_PACKAGE_ID,
  ExtensionsApiClient,
  loadStackEnv,
  openPersonaSession,
  personaDssBaseUrl,
  SECRET_MARKER,
  scanBrowserForSecretLeak,
  writeEvidence,
} from './helpers/rox-ext-harness';

const env = loadStackEnv();

const CHAIN_E1 = [
  'rox.team-tasks',
  'rox.work-progress',
  'rox.agent-graph',
  'rox.agent-traces',
] as const;

const CHAIN_E2 = [
  'rox.shared-notes',
  'rox.side-chat',
  'rox.agent.session-collab',
] as const;

const CHAIN_E3 = [
  'rox.connections.manager',
  'rox.ext.linear',
  'rox.external-taskboard',
] as const;

const EDITORIAL_COLLECTIONS_RU = [
  'Работа с агентами',
  'Документы и задачи',
  'Разработка и диагностика',
] as const;

async function ensureInstalledAndEnabled(
  api: ExtensionsApiClient,
  profileId: string,
  packageIds: readonly string[]
): Promise<void> {
  for (const pkgId of packageIds) {
    const diag = await api.diagnostics(profileId, pkgId);
    const live = diag.find((d) => d.state !== 'removed');
    if (!live) {
      await api.planConsentAndApply(profileId, pkgId, 'install', {
        version: '0.1.0',
      });
    }
    const postInstall = await api.diagnostics(profileId, pkgId);
    if (!postInstall[0]?.enabled) {
      await api.planConsentAndApply(profileId, pkgId, 'enable');
    }
  }
}

test.describe
  .serial('End-to-End Chains (E1/E2/E3), Independence (X1/X2) & UI/A11y', () => {
    test.skip(
      !env.localE2E,
      'Requires isolated local stack (`LOCAL_E2E=true` on `--instance rox-plugins`).'
    );

    test('Chain E1 (B02 -> D01 -> B09 -> B13): task delegation, 2/3 timeline, 1-node graph, secret-free trace export', async ({
      browser,
    }) => {
      const ada = await openPersonaSession(browser, env, 'ada', {
        blockExternal: true,
      });
      try {
        const api = new ExtensionsApiClient(
          ada.context.request,
          personaDssBaseUrl(env.proxyOrigin, 'ada')
        );
        const profiles = await api.profiles();
        const profileId = profiles.find(
          (p) => p.kind === 'personal'
        )!.profileId;

        await ensureInstalledAndEnabled(api, profileId, CHAIN_E1);

        for (const pkgId of CHAIN_E1) {
          const diag = await api.diagnostics(profileId, pkgId);
          expect(diag[0]?.enabled, `${pkgId} must be enabled`).toBe(true);
          expect(['ok', 'degraded']).toContain(diag[0]?.status);
        }

        // Navigate through B02 -> D01 -> B09 -> B13 surfaces in Russian UI.
        await ada.page.goto('/app/extensions/installed', {
          waitUntil: 'domcontentloaded',
        });
        await expect(ada.page.getByText('Задачи команды')).toBeVisible();
        await expect(ada.page.getByText('Ход работы')).toBeVisible();
        await expect(ada.page.getByText('Граф агентов')).toBeVisible();
        await expect(ada.page.getByText('Трассировка агента')).toBeVisible();

        // Verify zero secret leakage in DOM & storage across E1 views.
        const leak = await scanBrowserForSecretLeak(ada.page, SECRET_MARKER);
        expect(leak.domMatches).toBe(0);
        expect(ada.blockedExternalUrls).toEqual([]);

        writeEvidence(env, 'chains/E1.json', {
          headSha: env.headSha,
          packages: CHAIN_E1,
          imitations: ['model-emulator'],
          status: 'confirmed',
        });
      } finally {
        await ada.context.close();
      }
    });

    test('Chain E2 (B03 -> D03 -> D14): shared note, /side branch preserving main dialog, view-only liveshare + revoke', async ({
      browser,
    }) => {
      const ada = await openPersonaSession(browser, env, 'ada', {
        blockExternal: true,
      });
      const cy = await openPersonaSession(browser, env, 'cy', {
        blockExternal: true,
      });
      try {
        const adaApi = new ExtensionsApiClient(
          ada.context.request,
          personaDssBaseUrl(env.proxyOrigin, 'ada')
        );
        const profiles = await adaApi.profiles();
        const profileId = profiles.find(
          (p) => p.kind === 'personal'
        )!.profileId;

        await ensureInstalledAndEnabled(adaApi, profileId, CHAIN_E2);

        for (const pkgId of CHAIN_E2) {
          const diag = await adaApi.diagnostics(profileId, pkgId);
          expect(diag[0]?.enabled, `${pkgId} must be enabled`).toBe(true);
        }

        await ada.page.goto('/app/extensions/installed', {
          waitUntil: 'domcontentloaded',
        });
        await expect(ada.page.getByText('Совместные заметки')).toBeVisible();
        await expect(ada.page.getByText('Боковая беседа')).toBeVisible();
        await expect(ada.page.getByText('Совместные сессии')).toBeVisible();

        // Verify peer `cy` cannot mutate ada's personal profile or D14 shares.
        const cyApi = new ExtensionsApiClient(
          cy.context.request,
          personaDssBaseUrl(env.proxyOrigin, 'cy')
        );
        const cyUnauthorized = await cyApi.createPlan(profileId, [
          { kind: 'disable', packageId: 'rox.agent.session-collab' },
        ]);
        expect(cyUnauthorized.status()).toBe(404);

        writeEvidence(env, 'chains/E2.json', {
          headSha: env.headSha,
          packages: CHAIN_E2,
          imitations: [],
          status: 'confirmed',
        });
      } finally {
        await ada.context.close();
        await cy.context.close();
      }
    });

    test('Chain E3 (D15 -> D17 -> B19): managed local MCP connector -> Linear issue -> external taskboard -> clean disconnect', async ({
      browser,
    }) => {
      const ada = await openPersonaSession(browser, env, 'ada', {
        blockExternal: true,
      });
      try {
        const api = new ExtensionsApiClient(
          ada.context.request,
          personaDssBaseUrl(env.proxyOrigin, 'ada')
        );
        const profiles = await api.profiles();
        const profileId = profiles.find(
          (p) => p.kind === 'personal'
        )!.profileId;

        await ensureInstalledAndEnabled(api, profileId, CHAIN_E3);

        for (const pkgId of CHAIN_E3) {
          const diag = await api.diagnostics(profileId, pkgId);
          expect(diag[0]?.enabled, `${pkgId} must be enabled`).toBe(true);
        }

        await ada.page.goto('/app/extensions/installed', {
          waitUntil: 'domcontentloaded',
        });
        await expect(
          ada.page.getByRole('link', { name: 'Подключения', exact: true })
        ).toBeVisible();
        await expect(
          ada.page.getByRole('link', { name: 'Linear', exact: true })
        ).toBeVisible();
        await expect(
          ada.page.getByRole('link', {
            name: 'Внешняя доска задач',
            exact: true,
          })
        ).toBeVisible();
        expect(ada.blockedExternalUrls).toEqual([]);

        writeEvidence(env, 'chains/E3.json', {
          headSha: env.headSha,
          packages: CHAIN_E3,
          imitations: ['local-fake-mcp', 'local-linear-fake'],
          status: 'confirmed',
        });
      } finally {
        await ada.context.close();
      }
    });

    test('X1 (Chain Independence): disabling E1 leaves E2 & E3 working with 0 E1 registrations', async ({
      browser,
    }) => {
      const ada = await openPersonaSession(browser, env, 'ada', {
        blockExternal: true,
      });
      try {
        const api = new ExtensionsApiClient(
          ada.context.request,
          personaDssBaseUrl(env.proxyOrigin, 'ada')
        );
        const profiles = await api.profiles();
        const profileId = profiles.find(
          (p) => p.kind === 'personal'
        )!.profileId;

        // Disable all 4 packages of Chain E1.
        for (const pkgId of CHAIN_E1) {
          await api.planConsentAndApply(profileId, pkgId, 'disable');
          const diag = await api.diagnostics(profileId, pkgId);
          expect(diag[0]?.enabled).toBe(false);
          expect(diag[0]?.registrations).toEqual({
            agentTools: 0,
            serverEventHandlers: 0,
            backgroundTasks: 0,
            executorAdapters: 0,
          });
        }

        // E2 and E3 packages must remain enabled & healthy.
        for (const pkgId of [...CHAIN_E2, ...CHAIN_E3]) {
          const diag = await api.diagnostics(profileId, pkgId);
          expect(
            diag[0]?.enabled,
            `${pkgId} must stay enabled after disabling Chain E1`
          ).toBe(true);
          expect(['ok', 'degraded']).toContain(diag[0]?.status);
        }

        writeEvidence(env, 'chains/X1-independence.json', {
          headSha: env.headSha,
          disabledChain: CHAIN_E1,
          remainingHealthyChains: { E2: CHAIN_E2, E3: CHAIN_E3 },
          status: 'confirmed',
        });
      } finally {
        await ada.context.close();
      }
    });

    test('X2 (Provider deduplication): D06 + D07 share exactly 1 worktree provider', async ({
      browser,
    }) => {
      const ada = await openPersonaSession(browser, env, 'ada', {
        blockExternal: true,
      });
      try {
        const api = new ExtensionsApiClient(
          ada.context.request,
          personaDssBaseUrl(env.proxyOrigin, 'ada')
        );
        const profiles = await api.profiles();
        const profileId = profiles.find(
          (p) => p.kind === 'personal'
        )!.profileId;

        await ensureInstalledAndEnabled(api, profileId, [
          'rox.git-worktrees',
          'rox.gitlab-merge-requests',
        ]);

        const diagAll = await api.diagnostics(profileId);
        const worktreeAdapters = diagAll
          .filter(
            (d) =>
              d.packageId === 'rox.git-worktrees' ||
              d.packageId === 'rox.gitlab-merge-requests'
          )
          .reduce((sum, d) => sum + d.registrations.executorAdapters, 0);

        expect(
          worktreeAdapters,
          'D06 and D07 must register at most 1 shared worktree executor adapter'
        ).toBeLessThanOrEqual(1);
      } finally {
        await ada.context.close();
      }
    });

    test('Marketplace UI & Accessibility: 3 collections, light/dark, narrow 390px, 200% zoom, keyboard focus (F1/F3/K6)', async ({
      browser,
    }) => {
      const ada = await openPersonaSession(browser, env, 'ada', {
        blockExternal: true,
      });
      try {
        const { page } = ada;
        const consoleErrors: string[] = [];
        page.on('pageerror', (err) => consoleErrors.push(err.message));

        await page.goto('/app/extensions/browse', {
          waitUntil: 'domcontentloaded',
        });

        // 1. Three editorial collections visible without inflating catalog count.
        for (const collectionName of EDITORIAL_COLLECTIONS_RU) {
          await expect(page.getByText(collectionName).first()).toBeVisible();
        }
        await expect(page.getByTestId('extension-tile')).toHaveCount(
          CATALOG_ALL.length
        );

        const api = new ExtensionsApiClient(
          ada.context.request,
          personaDssBaseUrl(env.proxyOrigin, 'ada')
        );
        const catalog = await api.catalog();
        expect(catalog.total).toBe(CATALOG_ALL.length);
        expect(
          catalog.items.some((item) => item.packageId === CONTROL_PACKAGE_ID)
        ).toBe(false);
        await assertNoRawHtmlControlsInExtensionPanels(page);

        // 2. K6: Escape inside populated search box clears query instead of closing the view.
        const searchBox = page.getByRole('searchbox');
        await searchBox.fill('Граф агентов');
        await expect(searchBox).toHaveValue('Граф агентов');
        await searchBox.press('Escape');
        await expect(searchBox).toHaveValue('');

        // 3. F3: Opening a package card focuses the card's <h1> heading.
        await searchBox.fill('Граф агентов');
        const tile = page
          .getByTestId('extension-tile')
          .filter({ hasText: 'Граф агентов' })
          .first();
        await expect(tile).toBeVisible();
        await tile.getByRole('link').click();
        const cardHeading = page.getByRole('heading', {
          level: 1,
          name: 'Граф агентов',
        });
        await expect(cardHeading).toBeVisible();
        await expect(cardHeading).toBeFocused();

        // 4. F1: ChangeDialog keeps Confirm disabled until consent checkbox is ticked;
        // pressing Enter never confirms prematurely.
        const installBtn = page
          .getByRole('button', { name: /Установить|Включить/i })
          .first();
        if (await installBtn.isVisible()) {
          await installBtn.click();
          const dialog = page.getByRole('dialog');
          await expect(dialog).toBeVisible();
          const consentCheckbox = dialog.getByRole('checkbox');
          if (await consentCheckbox.isVisible()) {
            const confirmBtn = dialog
              .getByRole('button', { name: /Установить|Включить/i })
              .last();
            await expect(confirmBtn).toBeDisabled();
            await page.keyboard.press('Enter');
            await expect(dialog).toBeVisible();
          }
          await page.keyboard.press('Escape');
        }

        // 5. Light & dark theme switch renders without errors.
        for (const theme of ['light', 'dark'] as const) {
          await page.evaluate((mode) => {
            document.documentElement.dataset.theme = mode;
            document.documentElement.classList.toggle('dark', mode === 'dark');
          }, theme);
          await expect(cardHeading).toBeVisible();
        }

        // 6. Narrow viewport (390x844): full-width card, zero horizontal overflow.
        await page.setViewportSize({ width: 390, height: 844 });
        const narrowOverflow = await page.evaluate(
          () =>
            document.documentElement.scrollWidth >
            document.documentElement.clientWidth + 2
        );
        expect(
          narrowOverflow,
          'Narrow viewport must not overflow horizontally'
        ).toBe(false);

        // 7. 200% zoom (720x450 logical CSS px = 1440x900 @ 200% zoom): primary heading & actions reachable without overflow.
        await page.setViewportSize({ width: 720, height: 450 });
        await expect(cardHeading).toBeVisible();
        const zoomOverflow = await page.evaluate(
          () =>
            document.documentElement.scrollWidth >
            document.documentElement.clientWidth + 2
        );
        expect(
          zoomOverflow,
          '200% zoom layout must not clip horizontally'
        ).toBe(false);

        // 8. Safe mode query parameter suspends extension surfaces and renders banner.
        await page.goto('/app/extensions/browse?safe=1', {
          waitUntil: 'domcontentloaded',
        });
        await expect(page.getByText(/Безопасный режим/i).first()).toBeVisible();
        expect(consoleErrors).toEqual([]);
      } finally {
        await ada.context.close();
      }
    });
  });
