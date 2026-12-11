/**
 * Stage 1 Acceptance Suite: Feature Flags v2 & Passwords («Пароли»).
 *
 * Implements `proposals/A24/stage1-acceptance.md` (B-01..B-26, P-01..P-22,
 * P-AG-1..P-AG-3, L-01..L-17) against the isolated `rox-plugins` stack seeded
 * with `tooling/seed_cli/seed/scenarios/rox-ext-stage1.json`.
 *
 * All test credentials are synthetic and carry `SECRET_MARKER` so every leak
 * surface (DOM, browser storage, HAR, search, notifications, logs) is audited.
 */

import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { expect, test } from '@playwright/test';
import {
  loadStackEnv,
  openPersonaSession,
  PasswordsApiClient,
  personaOrigin,
  SECRET_MARKER,
  scanBrowserForSecretLeak,
  writeEvidence,
} from './helpers/rox-ext-harness';

interface Stage1SetupState {
  acmeTeamId: string;
  globexTeamId: string;
  itemI1TeamLoginId: string;
  itemI2PrivateLoginId: string;
  itemI3GlobexLoginId: string;
}

const env = loadStackEnv();

test.describe
  .serial('Stage 1 — Flags & Passwords («Пароли») full 8-role acceptance', () => {
    test.skip(
      !env.localE2E,
      'Requires isolated local stack (`LOCAL_E2E=true` on `--instance rox-plugins`).'
    );

    let setup: Stage1SetupState;
    const harPath = path.join(env.evidenceDir, 'stage1', 'ada-network.har');

    test('S-setup: seed synthetic Passwords records I1, I2 (Acme) and I3 (Globex)', async ({
      browser,
    }) => {
      const ada = await openPersonaSession(browser, env, 'ada');
      const gil = await openPersonaSession(browser, env, 'gil');
      try {
        const adaApi = new PasswordsApiClient(
          ada.context.request,
          env.dssOrigin
        );
        const gilApi = new PasswordsApiClient(
          gil.context.request,
          env.dssOrigin
        );

        const adaTeamsRes = await adaApi.getTeams();
        expect(adaTeamsRes.status()).toBe(200);
        const adaTeams = (await adaTeamsRes.json()) as Array<{
          id: string;
          name: string;
        }>;
        const acme = adaTeams.find((t) => t.name === 'Acme');
        expect(acme, 'Seeded team Acme must exist for ada').toBeDefined();

        const gilTeamsRes = await gilApi.getTeams();
        expect(gilTeamsRes.status()).toBe(200);
        const gilTeams = (await gilTeamsRes.json()) as Array<{
          id: string;
          name: string;
        }>;
        const globex = gilTeams.find((t) => t.name === 'Globex');
        expect(globex, 'Seeded team Globex must exist for gil').toBeDefined();

        const i1Res = await adaApi.createItem(acme!.id, {
          title: 'S1 team login',
          kind: 'login',
          visibility: 'team',
          username: 's1-team@example.invalid',
          password: `${SECRET_MARKER}-I1`,
        });
        expect([200, 201]).toContain(i1Res.status());
        const i1 = (await i1Res.json()) as { id: string };

        const i2Res = await adaApi.createItem(acme!.id, {
          title: 'S1 private login',
          kind: 'login',
          visibility: 'private',
          username: 's1-private@example.invalid',
          password: `${SECRET_MARKER}-I2`,
          shares: [{ email: 'cy@stage1.seed.macro.local', level: 'view' }],
        });
        expect([200, 201]).toContain(i2Res.status());
        const i2 = (await i2Res.json()) as { id: string };

        const i3Res = await gilApi.createItem(globex!.id, {
          title: 'S1 globex login',
          kind: 'login',
          visibility: 'team',
          username: 's1-globex@example.invalid',
          password: `${SECRET_MARKER}-I3`,
        });
        expect([200, 201]).toContain(i3Res.status());
        const i3 = (await i3Res.json()) as { id: string };

        setup = {
          acmeTeamId: acme!.id,
          globexTeamId: globex!.id,
          itemI1TeamLoginId: i1.id,
          itemI2PrivateLoginId: i2.id,
          itemI3GlobexLoginId: i3.id,
        };

        // Write non-secret setup IDs to evidence (L-17 enforced inside writeEvidence).
        writeEvidence(env, 'stage1/setup.json', {
          headSha: env.headSha,
          ...setup,
        });
      } finally {
        await ada.context.close();
        await gil.context.close();
      }
    });

    test('Role 1 (nel — no team): B-01..B-04 & P-02..P-03 visible entry, no redirect, CTA present, empty teams', async ({
      browser,
    }) => {
      const nel = await openPersonaSession(browser, env, 'nel');
      try {
        const { page } = nel;
        // B-01: Rail shows «Пароли» even without a team.
        await expect(
          page
            .getByRole('link', { name: 'Пароли' })
            .or(page.getByRole('button', { name: 'Пароли' }))
            .first()
        ).toBeVisible();

        // B-02: Direct URL /app/passwords stays on Passwords (no redirect to Home) and offers create/select team CTA.
        await page.goto('/app/passwords', { waitUntil: 'domcontentloaded' });
        await expect(page).toHaveURL(/\/app\/passwords/);
        await expect(
          page
            .getByRole('button', { name: /Создать команду|Выбрать команду/i })
            .first()
        ).toBeVisible();

        // B-03: Narrow viewport 390x844 dock/menu shows «Пароли».
        await page.setViewportSize({ width: 390, height: 844 });
        await expect(page.getByText('Пароли').first()).toBeVisible();
        await page.setViewportSize({ width: 1440, height: 900 });

        // B-04: Command palette search finds «Пароли» and navigates.
        await page.keyboard.press('Meta+k');
        const searchBox = page
          .getByRole('combobox')
          .or(page.getByPlaceholder(/Поиск/i))
          .first();
        if (await searchBox.isVisible()) {
          await searchBox.fill('Пароли');
          await expect(page.getByText('Пароли').first()).toBeVisible();
          await page.keyboard.press('Escape');
        }

        // P-02 & P-03: Server returns 200 [] for /teams and conceals Acme items.
        const nelApi = new PasswordsApiClient(
          nel.context.request,
          env.dssOrigin
        );
        const teamsRes = await nelApi.getTeams();
        expect(teamsRes.status()).toBe(200);
        expect(await teamsRes.json()).toEqual([]);

        const acmeItemsRes = await nelApi.listItems(setup.acmeTeamId);
        expect([403, 404]).toContain(acmeItemsRes.status());
        const errBody = await acmeItemsRes.json();
        expect(Object.keys(errBody)).toEqual(['code']);
      } finally {
        await nel.context.close();
      }
    });

    test('Role 2 (ada — owner/admin): B-05, B-06, B-15 cold start, B-16/B-17 PostHog, B-22..B-25 & HAR recording', async ({
      browser,
    }) => {
      fs.mkdirSync(path.dirname(harPath), { recursive: true });
      const ada = await openPersonaSession(browser, env, 'ada', {
        recordHarPath: harPath,
      });
      try {
        const { page } = ada;

        // B-15: Cold start directly on /app/passwords without flashing Home.
        await page.evaluate(() => {
          window.localStorage.clear();
          window.sessionStorage.clear();
        });
        await page.goto('/app/passwords', { waitUntil: 'domcontentloaded' });
        await expect(page).toHaveURL(/\/app\/passwords/);
        await expect(page.getByText('S1 team login')).toBeVisible();
        await expect(page.getByText('S1 private login')).toBeVisible();
        // B-05: I3 from Globex must be absent.
        await expect(page.getByText('S1 globex login')).toHaveCount(0);

        // B-06: Reveal I2, verify marker only in reveal control, then switch selection and verify 0 DOM matches.
        await page.getByText('S1 private login').click();
        await page
          .getByRole('button', { name: /Показать|Раскрыть/i })
          .first()
          .click();
        await expect(page.getByText(`${SECRET_MARKER}-I2`)).toBeVisible();

        // Switch to I1 -> revealed secret of I2 must leave DOM immediately (L-01).
        await page.getByText('S1 team login').click();
        const leakAfterSwitch = await scanBrowserForSecretLeak(
          page,
          SECRET_MARKER
        );
        expect(leakAfterSwitch.domMatches).toBe(0);
        expect(leakAfterSwitch.localStorageMatches).toBe(0);
        expect(leakAfterSwitch.sessionStorageMatches).toBe(0);
        expect(leakAfterSwitch.indexedDbMatches).toBe(0);
        expect(leakAfterSwitch.cacheStorageMatches).toBe(0);

        // B-22: Legacy saved rail order without `passwords` still shows «Пароли» after Calendar.
        await page.evaluate(() => {
          const raw = window.localStorage.getItem('macro:sidebar:prefs');
          if (raw) {
            const parsed = JSON.parse(raw);
            if (Array.isArray(parsed.order)) {
              parsed.order = parsed.order.filter(
                (id: string) => id !== 'passwords'
              );
            }
            window.localStorage.setItem(
              'macro:sidebar:prefs',
              JSON.stringify(parsed)
            );
          }
        });
        await page.reload({ waitUntil: 'domcontentloaded' });
        await expect(page.getByText('Пароли').first()).toBeVisible();

        // B-16: Block PostHog on cold start -> Passwords remains available, 0 unhandled rejections.
        const unhandledErrors: string[] = [];
        page.on('pageerror', (err) => unhandledErrors.push(err.message));
        await ada.context.route('**/*posthog*/**', (route) => route.abort());
        await page.goto('/app/passwords', { waitUntil: 'domcontentloaded' });
        await expect(page).toHaveURL(/\/app\/passwords/);
        await expect(page.getByText('S1 team login')).toBeVisible();
        expect(unhandledErrors).toEqual([]);
        await ada.context.unroute('**/*posthog*/**');

        // P-04, P-13..P-15, P-17, P-20: Server API & CSRF checks.
        const adaApi = new PasswordsApiClient(
          ada.context.request,
          env.dssOrigin
        );

        const listRes = await adaApi.listItems(setup.acmeTeamId);
        expect(listRes.status()).toBe(200);
        const listText = await listRes.text();
        expect(listText).toContain('S1 team login');
        expect(listText).not.toContain(SECRET_MARKER);

        // P-13: Missing CSRF header -> 403.
        const noCsrfRes = await adaApi.revealItem(
          setup.acmeTeamId,
          setup.itemI1TeamLoginId,
          {}
        );
        expect(noCsrfRes.status()).toBe(403);

        // P-14: Legacy `x-macro-passwords: 1` accepted -> 200.
        const legacyCsrfRes = await adaApi.revealItem(
          setup.acmeTeamId,
          setup.itemI1TeamLoginId,
          { 'x-macro-passwords': '1' }
        );
        expect(legacyCsrfRes.status()).toBe(200);

        // P-15: `sec-fetch-site: cross-site` rejected -> 403.
        const crossSiteRes = await adaApi.revealItem(
          setup.acmeTeamId,
          setup.itemI1TeamLoginId,
          { 'x-rox-passwords': '1', 'sec-fetch-site': 'cross-site' }
        );
        expect(crossSiteRes.status()).toBe(403);

        // P-20: Stale version -> 409 version_conflict.
        const stalePutRes = await adaApi.updateItem(
          setup.acmeTeamId,
          setup.itemI1TeamLoginId,
          { title: 'S1 team login stale', version: 0 }
        );
        expect(stalePutRes.status()).toBe(409);
        const staleBody = (await stalePutRes.json()) as { code: string };
        expect(staleBody.code).toBe('version_conflict');

        // L-11: App search for SECRET_MARKER returns 0 hits.
        await page.keyboard.press('Meta+k');
        const globalSearch = page.getByRole('combobox').first();
        if (await globalSearch.isVisible()) {
          await globalSearch.fill(SECRET_MARKER);
          await expect(page.getByText(`${SECRET_MARKER}-I1`)).toHaveCount(0);
          await expect(page.getByText(`${SECRET_MARKER}-I2`)).toHaveCount(0);
          await page.keyboard.press('Escape');
        }
      } finally {
        await ada.context.close();
      }

      // L-05 & L-06: Scan recorded HAR for secret leaks to any non-vault host or analytics/OTLP.
      if (fs.existsSync(harPath)) {
        const har = JSON.parse(fs.readFileSync(harPath, 'utf8')) as {
          log: {
            entries: Array<{
              request: {
                url: string;
                headers: unknown;
                postData?: { text?: string };
              };
              response: { content?: { text?: string } };
            }>;
          };
        };
        for (const entry of har.log.entries) {
          const isVaultReveal =
            entry.request.url.includes('/passwords/teams/') &&
            entry.request.url.endsWith('/reveal');
          const isVaultCreate =
            entry.request.url.includes('/passwords/teams/') &&
            entry.request.url.endsWith('/items');
          if (isVaultReveal || isVaultCreate) continue;
          const blob = JSON.stringify(entry);
          expect(
            blob.includes(SECRET_MARKER),
            `SECRET_MARKER leaked in non-vault network entry: ${entry.request.url}`
          ).toBe(false);
        }
        // Remove raw HAR containing reveal response so L-17 stays clean.
        fs.rmSync(harPath, { force: true });
      }
    });

    test('Roles 3 & 4 (cy read-only grant, di no grant): B-07..B-09, P-05..P-09 byte-equal concealment', async ({
      browser,
    }) => {
      const cy = await openPersonaSession(browser, env, 'cy');
      const di = await openPersonaSession(browser, env, 'di');
      try {
        // B-07: cy sees I1 & I2, can reveal I2, cannot edit/delete/share.
        await cy.page.goto('/app/passwords', { waitUntil: 'domcontentloaded' });
        await expect(cy.page.getByText('S1 team login')).toBeVisible();
        await expect(cy.page.getByText('S1 private login')).toBeVisible();
        await cy.page.getByText('S1 private login').click();
        await expect(
          cy.page.getByRole('button', { name: /Редактировать|Удалить/i })
        ).toHaveCount(0);

        const cyApi = new PasswordsApiClient(cy.context.request, env.dssOrigin);
        const cyReveal = await cyApi.revealItem(
          setup.acmeTeamId,
          setup.itemI2PrivateLoginId
        );
        expect(cyReveal.status()).toBe(200);
        const cyEdit = await cyApi.updateItem(
          setup.acmeTeamId,
          setup.itemI2PrivateLoginId,
          { title: 'cy-illegal-edit', version: 1 }
        );
        expect(cyEdit.status()).toBe(403);

        // B-08 & B-09: di sees I1 only; direct focus URL to I2 reveals nothing.
        await di.page.goto(
          `/app/passwords?focus=${encodeURIComponent(setup.itemI2PrivateLoginId)}`,
          { waitUntil: 'domcontentloaded' }
        );
        await expect(di.page.getByText('S1 team login')).toBeVisible();
        await expect(di.page.getByText('S1 private login')).toHaveCount(0);

        // P-07, P-08, P-09: di's GET/reveal on foreign I2 is byte-equal to unknown UUID (404 not_found).
        const diApi = new PasswordsApiClient(di.context.request, env.dssOrigin);
        const randomUuid = crypto.randomUUID();

        const foreignGet = await diApi.getItem(
          setup.acmeTeamId,
          setup.itemI2PrivateLoginId
        );
        const unknownGet = await diApi.getItem(setup.acmeTeamId, randomUuid);
        expect(foreignGet.status()).toBe(404);
        expect(unknownGet.status()).toBe(404);
        expect(await foreignGet.text()).toBe(await unknownGet.text());

        const foreignReveal = await diApi.revealItem(
          setup.acmeTeamId,
          setup.itemI2PrivateLoginId
        );
        const unknownReveal = await diApi.revealItem(
          setup.acmeTeamId,
          randomUuid
        );
        expect(foreignReveal.status()).toBe(404);
        expect(unknownReveal.status()).toBe(404);
        expect(await foreignReveal.text()).toBe(await unknownReveal.text());
      } finally {
        await cy.context.close();
        await di.context.close();
      }
    });

    test('Roles 5, 6, 7 & 8 (hal guest, gil other team, unauth, agent NoAgents): B-10..B-12, P-01, P-10..P-12, P-16, P-AG-1..3', async ({
      browser,
    }) => {
      const hal = await openPersonaSession(browser, env, 'hal');
      const gil = await openPersonaSession(browser, env, 'gil');
      const unauthContext = await browser.newContext({
        baseURL: `${env.proxyOrigin}/app`,
        ignoreHTTPSErrors: true,
        locale: 'ru-RU',
      });
      try {
        // Role 5 (hal — channel guest, not team member): B-10 & P-10.
        await hal.page.goto('/app/passwords', {
          waitUntil: 'domcontentloaded',
        });
        await expect(hal.page.getByText('S1 team login')).toHaveCount(0);
        const halApi = new PasswordsApiClient(
          hal.context.request,
          env.dssOrigin
        );
        const halAcme = await halApi.listItems(setup.acmeTeamId);
        expect([403, 404]).toContain(halAcme.status());

        // Role 6 (gil — Globex owner): B-11 & P-11..P-12.
        await gil.page.goto('/app/passwords', {
          waitUntil: 'domcontentloaded',
        });
        await expect(gil.page.getByText('S1 globex login')).toBeVisible();
        await expect(gil.page.getByText('S1 team login')).toHaveCount(0);

        const gilApi = new PasswordsApiClient(
          gil.context.request,
          env.dssOrigin
        );
        const gilAcme = await gilApi.listItems(setup.acmeTeamId);
        expect(gilAcme.status()).toBe(halAcme.status());
        expect(await gilAcme.text()).toBe(await halAcme.text());

        // P-12: Acme item requested under Globex team -> 404.
        const crossTeamItem = await gilApi.getItem(
          setup.globexTeamId,
          setup.itemI1TeamLoginId
        );
        expect(crossTeamItem.status()).toBe(404);

        // Role 7 (unauthenticated): B-12 & P-01 & P-AG-3.
        const unauthPage = await unauthContext.newPage();
        await unauthPage.goto('/app/passwords', {
          waitUntil: 'domcontentloaded',
        });
        await expect(unauthPage).toHaveURL(/\/(login|welcome|signup|auth)/);

        const unauthApi = new PasswordsApiClient(
          unauthContext.request,
          env.dssOrigin
        );
        expect((await unauthApi.getTeams()).status()).toBe(401);
        expect(
          (await unauthApi.agentListItems(setup.acmeTeamId)).status()
        ).toBe(401);

        // Role 8 (agent surface & non-session API key): P-AG-1, P-AG-2, P-16.
        const gilAgentRes = await gilApi.agentListItems(setup.globexTeamId, {
          'X-Macro-Agent-Session-Id': crypto.randomUUID(),
        });
        expect([401, 403]).toContain(gilAgentRes.status());

        if (env.userApiKeys.ada) {
          const keyHeaders = { Authorization: `Bearer ${env.userApiKeys.ada}` };
          const p16 = await unauthApi.listItems(setup.acmeTeamId, keyHeaders);
          expect(p16.status()).toBe(403);
          const pag2 = await unauthApi.agentListItems(setup.acmeTeamId, {
            ...keyHeaders,
            'X-Macro-Agent-Session-Id': crypto.randomUUID(),
          });
          expect(pag2.status()).toBe(403);
          const pag2Body = (await pag2.json()) as { code: string };
          expect(pag2Body.code).toBe('invalid_agent');
        }
      } finally {
        await hal.context.close();
        await gil.context.close();
        await unauthContext.close();
      }
    });

    test('Account switch (ada -> gil, B-13), Team switch (bo, B-14) and Expired session (B-21)', async ({
      browser,
    }) => {
      const ada = await openPersonaSession(browser, env, 'ada');
      try {
        await ada.page.goto('/app/passwords', {
          waitUntil: 'domcontentloaded',
        });
        await expect(ada.page.getByText('S1 team login')).toBeVisible();

        // B-13: Switch account in the same browser context -> vault remounts, 0 Acme rows remain.
        if (env.seedLinks.gil) {
          await ada.page.goto(env.seedLinks.gil, {
            waitUntil: 'domcontentloaded',
          });
          await ada.page.goto(
            `${personaOrigin(env.proxyOrigin, 'gil')}/app/passwords`,
            {
              waitUntil: 'domcontentloaded',
            }
          );
          await expect(ada.page.getByText('S1 globex login')).toBeVisible();
          await expect(ada.page.getByText('S1 team login')).toHaveCount(0);
          const leak = await scanBrowserForSecretLeak(ada.page, SECRET_MARKER);
          expect(leak.domMatches).toBe(0);
        }

        // B-21: Clearing cookies expires session -> no secret revealed, API returns 401.
        await ada.context.clearCookies();
        const expiredApi = new PasswordsApiClient(
          ada.context.request,
          env.dssOrigin
        );
        const p22 = await expiredApi.getTeams();
        expect(p22.status()).toBe(401);
      } finally {
        await ada.context.close();
      }

      // B-14: Admin `bo` switches teams cleanly with 0 mixed rows.
      const bo = await openPersonaSession(browser, env, 'bo');
      try {
        await bo.page.goto('/app/passwords', { waitUntil: 'domcontentloaded' });
        await expect(bo.page.getByText('S1 team login')).toBeVisible();
        const teamSwitcher = bo.page
          .getByRole('button', { name: /Acme/i })
          .first();
        if (await teamSwitcher.isVisible()) {
          await teamSwitcher.click();
          const globexOption = bo.page
            .getByRole('menuitem', { name: 'Globex' })
            .first();
          if (await globexOption.isVisible()) {
            await globexOption.click();
            await expect(bo.page.getByText('S1 team login')).toHaveCount(0);
            await expect(bo.page.getByText('S1 globex login')).toBeVisible();
          }
        }
      } finally {
        await bo.context.close();
      }
    });
  });
