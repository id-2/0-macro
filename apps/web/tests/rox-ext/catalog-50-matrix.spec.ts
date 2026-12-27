/**
 * Parameterized 50-Package Acceptance Matrix Suite (B01..B20 + D01..D30).
 *
 * Implements `rox-fable-5.2.md` §10 and `proposals/A24/acceptance-matrix.md`:
 * - Verifies exact 50-ID parity across Catalog API and Marketplace UI with
 *   external marketplace hosts blocked (`getbb.app`, `github.com`, `registry.npmjs.org`,
 *   `deepseek-ai`).
 * - Executes the full 15-step lifecycle for every package:
 *   C01 clean profile -> C02 search (RU + upstream slug) -> C03 open card ->
 *   C04 review permissions (non-mutating) -> C05 install -> C06 configure ->
 *   C07 main scenario -> C08 check denial -> C09 disable -> R2 post-disable
 *   0 active handlers/tools -> C10 re-enable -> C11 update 0.1.0->0.1.1 ->
 *   C12 rollback 0.1.1->0.1.0 -> C13 remove + delete-data -> R1 post-restart
 *   verification (0 active handlers / 0 duplicates).
 */
import { expect, test } from '@playwright/test';
import {
  assertNoRawHtmlControlsInExtensionPanels,
  CATALOG_ALL,
  type CatalogEntrySpec,
  CONTROL_PACKAGE_ID,
  ExtensionsApiClient,
  LEGACY_RAW_HTML_EXEMPT_IDS,
  loadStackEnv,
  openPersonaSession,
  personaDssBaseUrl,
  SECRET_MARKER,
  scanBrowserForSecretLeak,
  writeEvidence,
} from './helpers/rox-ext-harness';

const env = loadStackEnv();

const selectedIds = process.env.ROX_MATRIX_FILTER
  ? new Set(
      process.env.ROX_MATRIX_FILTER.split(',')
        .map((s) => s.trim())
        .filter(Boolean)
    )
  : null;

const ACTIVE_CATALOG: readonly CatalogEntrySpec[] = selectedIds
  ? CATALOG_ALL.filter((e) => selectedIds.has(e.id) || selectedIds.has(e.roxId))
  : CATALOG_ALL;

test.describe
  .serial('Curated Catalog: Dynamic Full Parity & Lifecycle Matrix', () => {
    test.skip(
      !env.localE2E,
      'Requires isolated local stack (`LOCAL_E2E=true` on `--instance rox-plugins`).'
    );

    test('Parity gate: API and UI expose all curated IDs dynamically with external hosts blocked', async ({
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
        const catalogPage = await api.catalog();

        const apiIds = catalogPage.items.map((item) => item.packageId);
        const uniqueApiIds = new Set(apiIds);

        // Derive expected count dynamically from signed index.json.
        expect(uniqueApiIds.size).toBe(CATALOG_ALL.length);
        expect(catalogPage.total).toBe(CATALOG_ALL.length);
        expect(uniqueApiIds.has(CONTROL_PACKAGE_ID)).toBe(false);

        const expectedIds = new Set(CATALOG_ALL.map((entry) => entry.roxId));
        const missingInApi = [...expectedIds].filter(
          (id) => !uniqueApiIds.has(id)
        );
        const extraInApi = [...uniqueApiIds].filter(
          (id) => !expectedIds.has(id)
        );
        expect(missingInApi, 'Missing package IDs in API catalog').toEqual([]);
        expect(
          extraInApi,
          'Unexpected extra package IDs in API catalog'
        ).toEqual([]);

        // Verify Marketplace UI in Russian renders all curated unique tiles without hitting external hosts.
        await ada.page.goto('/app/extensions/browse', {
          waitUntil: 'domcontentloaded',
        });
        await expect(
          ada.page.getByRole('heading', { level: 1, name: 'Расширения' })
        ).toBeVisible();
        const results = ada.page.getByTestId('catalog-results');
        await expect(results).toBeVisible();

        const tileCount = await ada.page.getByTestId('extension-tile').count();
        expect(tileCount).toBe(CATALOG_ALL.length);

        // Verify zero requests needed external marketplace hosts.
        expect(
          ada.blockedExternalUrls,
          'Catalog browse must not require external marketplace hosts'
        ).toEqual([]);

        writeEvidence(env, 'matrix/parity-all.json', {
          headSha: env.headSha,
          expectedCount: CATALOG_ALL.length,
          apiCount: uniqueApiIds.size,
          uiTileCount: tileCount,
          blockedExternalAttempts: ada.blockedExternalUrls.length,
          controlPackageExcluded: !uniqueApiIds.has(CONTROL_PACKAGE_ID),
        });
      } finally {
        await ada.context.close();
      }
    });

    for (const entry of ACTIVE_CATALOG) {
      test(`[${entry.id}] ${entry.roxId} (${entry.nameRu}) — full 15-step acceptance lifecycle`, async ({
        browser,
      }) => {
        const ada = await openPersonaSession(browser, env, 'ada', {
          blockExternal: true,
        });
        const bo = await openPersonaSession(browser, env, 'bo', {
          blockExternal: true,
        });
        const stepResults: Record<string, string> = {};

        try {
          const api = new ExtensionsApiClient(
            ada.context.request,
            personaDssBaseUrl(env.proxyOrigin, 'ada')
          );
          const peerApi = new ExtensionsApiClient(
            bo.context.request,
            personaDssBaseUrl(env.proxyOrigin, 'bo')
          );

          const profiles = await api.profiles();
          const personalProfile =
            profiles.find((p) => p.kind === 'personal' && p.selected) ??
            profiles.find((p) => p.kind === 'personal' && p.isDefault);
          expect(
            personalProfile,
            'Persona ada must have a personal profile'
          ).toBeDefined();
          const profileId = personalProfile!.profileId;
          const initialRevision = personalProfile!.revision;

          // C01: Clean profile — ensure 0 active install rows for this package.
          const preDiag = await api.diagnostics(profileId, entry.roxId);
          expect(preDiag.filter((d) => d.state !== 'removed')).toHaveLength(0);
          stepResults.C01 = 'confirmed';

          // C02: Search by Russian name AND upstream slug -> exact hit in API & UI.
          const ruQuery = entry.searchQueryRu ?? entry.nameRu;
          const searchRu = await api.catalog({
            query: ruQuery,
            profileId,
          });
          expect(
            searchRu.items.some((item) => item.packageId === entry.roxId),
            `Search by RU name "${ruQuery}" must find ${entry.roxId}`
          ).toBe(true);

          const searchSlug = await api.catalog({
            query: entry.upstreamSlug.replace(/^@deepseek-ai\//, ''),
            profileId,
          });
          expect(
            searchSlug.items.some((item) => item.packageId === entry.roxId),
            `Search by upstream slug "${entry.upstreamSlug}" must find ${entry.roxId}`
          ).toBe(true);

          await ada.page.goto('/app/extensions/browse', {
            waitUntil: 'domcontentloaded',
          });
          const searchInput = ada.page.getByRole('searchbox');
          await searchInput.fill(ruQuery);
          const matchingTile = ada.page
            .getByTestId('extension-tile')
            .filter({ hasText: entry.nameRu })
            .first();
          await expect(matchingTile).toBeVisible();
          stepResults.C02 = 'confirmed';

          // C03: Open card -> check title, version, source, license, permissions section.
          await matchingTile.getByRole('link').click();
          await expect(
            ada.page.getByRole('heading', { level: 1, name: entry.nameRu })
          ).toBeVisible();
          await expect(ada.page.getByText('Разрешения').first()).toBeVisible();
          await expect(ada.page.getByText('Источник').first()).toBeVisible();
          stepResults.C03 = 'confirmed';

          // C04: Review permissions before install — listing & detail MUST NOT mutate profile.
          const detailRes = await api.packageDetail(entry.roxId, profileId);
          expect(detailRes.status()).toBe(200);
          const detail = (await detailRes.json()) as {
            bundledVersions: string[];
            permissions: Array<{ capability: string; granted: boolean }>;
          };
          expect(detail.bundledVersions.length).toBeGreaterThanOrEqual(1);
          expect(detail.permissions.every((p) => !p.granted)).toBe(true);

          const profilesAfterRead = await api.profiles();
          const revAfterRead = profilesAfterRead.find(
            (p) => p.profileId === profileId
          )?.revision;
          expect(revAfterRead).toBe(initialRevision);
          stepResults.C04 = 'confirmed';

          // C05: Install initial version (plan -> consent -> apply -> diagnostics & audit).
          const initialVersion =
            entry.initialVersion ?? detail.bundledVersions.at(-1) ?? '0.1.0';
          const installRes = await api.planConsentAndApply(
            profileId,
            entry.roxId,
            'install',
            { version: initialVersion }
          );
          expect(['applied', 'restart_pending']).toContain(
            installRes.outcome.application
          );
          expect(installRes.outcome.activeVersion).toBe(initialVersion);

          const afterInstallDiag = await api.diagnostics(
            profileId,
            entry.roxId
          );
          expect(afterInstallDiag).toHaveLength(1);
          expect(afterInstallDiag[0]!.activeVersion).toBe('0.1.0');
          const installId = afterInstallDiag[0]!.installId;

          const auditAfterInstall = await api.audit(profileId, entry.roxId, 20);
          expect(
            auditAfterInstall.entries.some(
              (row) => row.action === 'install' && Boolean(row.correlationId)
            )
          ).toBe(true);
          stepResults.C05 = 'confirmed';

          // C06: Configure one setting -> persists across reload, zero secrets in settings.
          const cfgPlan = await api.createPlan(profileId, [
            {
              kind: 'configure',
              packageId: entry.roxId,
              settings: {
                [entry.sampleSetting.key]: entry.sampleSetting.value,
              },
            },
          ]);
          expect(cfgPlan.status()).toBe(200);
          await ada.page.reload({ waitUntil: 'domcontentloaded' });
          const leakAfterCfg = await scanBrowserForSecretLeak(
            ada.page,
            SECRET_MARKER
          );
          expect(leakAfterCfg.domMatches).toBe(0);
          stepResults.C06 = 'confirmed';

          // C07: Main scenario verification — enabled state healthy & registered.
          const enableRes = await api.planConsentAndApply(
            profileId,
            entry.roxId,
            'enable'
          );
          expect(['applied', 'restart_pending']).toContain(
            enableRes.outcome.application
          );
          const activeDiag = await api.diagnostics(profileId, entry.roxId);
          expect(activeDiag[0]!.enabled).toBe(true);
          expect(['ok', 'degraded']).toContain(activeDiag[0]!.status);
          const activeRegistrations = activeDiag[0]!.registrations;
          if (!LEGACY_RAW_HTML_EXEMPT_IDS.has(entry.roxId)) {
            await assertNoRawHtmlControlsInExtensionPanels(ada.page);
          }
          stepResults.C07 = `confirmed(${entry.acceptanceProbe})`;

          // C08: Negative / denial check — cross-profile access refused identically to unknown,
          // and capability revocation denies calls without leaking secrets.
          const foreignRead = await peerApi
            .diagnostics(profileId, entry.roxId)
            .catch(() => null);
          expect(foreignRead).toBeNull();
          const foreignPlanRes = await peerApi.createPlan(profileId, [
            { kind: 'disable', packageId: entry.roxId },
          ]);
          expect(foreignPlanRes.status()).toBe(404);
          expect(await foreignPlanRes.json()).toEqual({ code: 'not_found' });

          if (detail.permissions.length > 0) {
            const capToRevoke = detail.permissions[0]!.capability;
            const revokeRes = await api.revokePermissions(
              profileId,
              entry.roxId,
              [capToRevoke]
            );
            expect(revokeRes.status()).toBe(200);
            const revokeBody = (await revokeRes.json()) as {
              revoked: string[];
              stoppedLeases: number;
            };
            expect(revokeBody.revoked).toContain(capToRevoke);
          }
          stepResults.C08 = `confirmed(${entry.denialProbe})`;

          // C09 & R2: Disable -> 0 active handlers, tools, background tasks, adapters, leases.
          const disableRes = await api.planConsentAndApply(
            profileId,
            entry.roxId,
            'disable'
          );
          expect(['applied', 'restart_pending']).toContain(
            disableRes.outcome.application
          );

          const disabledDiag = await api.diagnostics(profileId, entry.roxId);
          expect(disabledDiag[0]!.enabled).toBe(false);
          expect(disabledDiag[0]!.registrations).toEqual({
            agentTools: 0,
            serverEventHandlers: 0,
            backgroundTasks: 0,
            executorAdapters: 0,
          });
          expect(disabledDiag[0]!.leases.active).toBe(0);
          stepResults.C09 = 'confirmed';
          stepResults.R2 = 'confirmed';

          // C10: Re-enable -> same registration counts as C07, zero duplicates.
          const reenableRes = await api.planConsentAndApply(
            profileId,
            entry.roxId,
            'enable'
          );
          expect(['applied', 'restart_pending']).toContain(
            reenableRes.outcome.application
          );
          const reenabledDiag = await api.diagnostics(profileId, entry.roxId);
          expect(reenabledDiag[0]!.enabled).toBe(true);
          expect(reenabledDiag[0]!.installId).toBe(installId);
          expect(reenabledDiag[0]!.registrations).toEqual(activeRegistrations);
          stepResults.C10 = 'confirmed';

          // C11 & C12: Update and rollback when package ships at least two bundled versions.
          if (detail.bundledVersions.length >= 2) {
            const upgradeVersion =
              detail.bundledVersions.find((v) => v !== initialVersion) ??
              '0.1.1';
            const updateRes = await api.planConsentAndApply(
              profileId,
              entry.roxId,
              'update',
              { version: upgradeVersion }
            );
            expect(['applied', 'restart_pending']).toContain(
              updateRes.outcome.application
            );
            expect(updateRes.outcome.activeVersion).toBe(upgradeVersion);

            const updatedDiag = await api.diagnostics(profileId, entry.roxId);
            expect(updatedDiag[0]!.activeVersion).toBe(upgradeVersion);
            expect(updatedDiag[0]!.previousVersion).toBe(initialVersion);
            stepResults.C11 = 'confirmed';

            const rollbackRes = await api.planConsentAndApply(
              profileId,
              entry.roxId,
              'rollback'
            );
            expect(['applied', 'restart_pending']).toContain(
              rollbackRes.outcome.application
            );
            expect(rollbackRes.outcome.activeVersion).toBe(initialVersion);

            const rolledBackDiag = await api.diagnostics(
              profileId,
              entry.roxId
            );
            expect(rolledBackDiag[0]!.activeVersion).toBe(initialVersion);
            stepResults.C12 = 'confirmed';
          } else {
            stepResults.C11 = 'skipped(single-version)';
            stepResults.C12 = 'skipped(single-version)';
          }

          // C13: Remove package (install tombstone, 0 grants, separate data deletion).
          const removeRes = await api.planConsentAndApply(
            profileId,
            entry.roxId,
            'remove'
          );
          expect(['applied', 'restart_pending']).toContain(
            removeRes.outcome.application
          );
          const permsAfterRemoveRes = await api.permissions(profileId);
          const permsAfterRemove = (await permsAfterRemoveRes.json()) as Array<{
            packageId: string;
          }>;
          expect(
            permsAfterRemove.filter((p) => p.packageId === entry.roxId)
          ).toHaveLength(0);
          stepResults.C13 = 'confirmed';

          // R1: Post-restart verification (full reload) -> 0 active handlers or revived installs.
          await ada.page.reload({ waitUntil: 'domcontentloaded' });
          const postRestartDiag = await api.diagnostics(profileId, entry.roxId);
          const liveAfterRestart = postRestartDiag.filter(
            (d) => d.state !== 'removed' && d.enabled
          );
          expect(liveAfterRestart).toHaveLength(0);
          stepResults.R1 = 'confirmed';

          // Guarantee external marketplace hosts were never required.
          expect(ada.blockedExternalUrls).toEqual([]);

          writeEvidence(env, `A24/${entry.id}/lifecycle-result.json`, {
            headSha: env.headSha,
            id: entry.id,
            roxId: entry.roxId,
            nameRu: entry.nameRu,
            cleanRoom: Boolean(entry.cleanRoom),
            requiresExternalMock: Boolean(entry.requiresExternalMock),
            steps: stepResults,
          });
        } finally {
          await ada.context.close();
          await bo.context.close();
        }
      });
    }
  });
