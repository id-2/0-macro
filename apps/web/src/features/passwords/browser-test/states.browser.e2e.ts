import { expect, type Page, test } from '@playwright/test';

const FIXTURE = '/src/features/passwords/browser-test/vault.html';

const VIEWPORTS = [
  { name: 'desktop', width: 1440, height: 900 },
  { name: 'phone', width: 390, height: 844 },
] as const;

type Viewport = (typeof VIEWPORTS)[number];

/**
 * The error code of the first list read, and the title of its state. A missing
 * vault and a refusal show the same state.
 */
const REFUSALS = [
  ['NOT_FOUND', 'No vault to open'],
  ['FORBIDDEN', 'No vault to open'],
  ['vault_unavailable', 'Passwords storage is unavailable'],
  ['NETWORK_ERROR', "Can't reach Rox. Check your connection."],
  ['SERVER_ERROR', 'Could not load Passwords'],
] as const;

async function press(page: Page, viewport: Viewport, name: string) {
  const button = page.getByRole('button', { name, exact: true });
  if (viewport.name === 'desktop') await button.click();
  else await button.tap();
}

/** The state panel never scrolls sideways at this width. */
async function fitsWidth(page: Page) {
  return page.evaluate(
    () => document.documentElement.scrollWidth <= window.innerWidth
  );
}

for (const viewport of VIEWPORTS) {
  test.describe(`${viewport.name} states`, () => {
    test.use({
      hasTouch: viewport.name !== 'desktop',
      isMobile: viewport.name !== 'desktop',
    });
    // The first load compiles the fixture under a cold dev server.
    test.setTimeout(360_000);

    test(`${viewport.name}: an account without a team is told how to start`, async ({
      page,
    }) => {
      await page.setViewportSize(viewport);
      await page.goto(`${FIXTURE}?noTeam=1`, { timeout: 240_000 });

      await expect(
        page.getByRole('heading', { name: 'Passwords is for teams' })
      ).toBeVisible({ timeout: 180_000 });
      await expect(
        page.getByText('create a team or accept an invitation')
      ).toBeVisible();
      // No vault exists for this account, so no vault control does either.
      await expect(
        page.getByRole('button', { name: 'New', exact: true })
      ).toHaveCount(0);
      await expect(page.getByText('Agent requested login')).toHaveCount(0);
      expect(await fitsWidth(page)).toBe(true);

      await press(page, viewport, 'Create a team');
      await expect(page.locator('body')).toHaveAttribute(
        'data-opened-create-team',
        'true'
      );
      await press(page, viewport, 'Open team settings');
      await expect(page.locator('body')).toHaveAttribute(
        'data-opened-team-settings',
        'true'
      );
    });

    for (const [code, title] of REFUSALS) {
      test(`${viewport.name}: a list read refused with ${code} shows its own state, and Retry opens the vault`, async ({
        page,
      }) => {
        await page.setViewportSize(viewport);
        await page.goto(`${FIXTURE}?load=${code}`, { timeout: 240_000 });

        const heading = page.getByRole('heading', { name: title });
        await expect(heading).toBeVisible({ timeout: 180_000 });
        // Nothing of the vault shows behind its state.
        await expect(page.getByText('Agent requested login')).toHaveCount(0);
        await expect(
          page.getByRole('button', { name: 'New', exact: true })
        ).toHaveCount(0);
        expect(await fitsWidth(page)).toBe(true);

        await press(page, viewport, 'Retry');
        await expect(
          page.getByText('Agent requested login').first()
        ).toBeVisible();
        await expect(heading).toHaveCount(0);
      });
    }
  });
}
