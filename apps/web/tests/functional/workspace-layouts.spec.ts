import { expect, type Page, test } from '@playwright/test';
import type {
  WorkspaceLayout,
  WorkspaceLayoutPatch,
} from '../../src/lib/service-clients/service-auth/generated/schemas';

const FIXTURE = '/tests/functional/workspace-layouts/index.html';

/** One account's layouts on the server, shared by the pages that use it. */
type Account = { layouts: WorkspaceLayout[] };

async function openWindow(page: Page, account: Account, query: string) {
  // The app defaults to Russian independently of the browser locale.
  await page.addInitScript(() => {
    localStorage.setItem('interface-language-v1', 'en');
  });
  await page.route('https://**', (route) => route.abort());
  await page.route('**/user/workspace-layouts**', async (route) => {
    const request = route.request();
    const id = new URL(request.url()).pathname.split('/workspace-layouts/')[1];
    const saved = account.layouts.find((layout) => layout.id === id);

    if (request.method() === 'GET') {
      return route.fulfill({ json: { layouts: account.layouts } });
    }
    if (request.method() === 'POST') {
      const layout: WorkspaceLayout = request.postDataJSON();
      account.layouts.push(layout);
      return route.fulfill({ status: 201, json: layout });
    }
    if (request.method() === 'PATCH' && saved) {
      const patch: WorkspaceLayoutPatch = request.postDataJSON();
      return route.fulfill({ json: Object.assign(saved, patch) });
    }
    account.layouts = account.layouts.filter((layout) => layout.id !== id);
    return route.fulfill({ status: 204 });
  });
  await page.goto(`${FIXTURE}?${query}`);
}

const pane = (page: Page, route: string) =>
  page.locator(`[data-route="${route}"]:visible`);

const widthOf = async (page: Page, route: string) =>
  (await pane(page, route).boundingBox())!.width;

/** Drags the divider on the right edge of `route`'s pane. */
async function dragDivider(page: Page, route: string, byPx: number) {
  const box = (await pane(page, route).boundingBox())!;
  const x = box.x + box.width + 3;
  const y = box.y + box.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + byPx, y, { steps: 8 });
  await page.mouse.up();
}

async function saveLayout(page: Page, name: string) {
  await page.getByRole('button', { name: 'Layouts' }).click();
  await page.getByRole('textbox', { name: 'Name for the current' }).fill(name);
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByRole('button', { name })).not.toHaveCount(0);
}

const row = (page: Page, name: string) =>
  page.getByRole('listitem').filter({ hasText: name });

test('opens the tabs, splits and sizes a layout was saved with on another device', async ({
  page,
  browser,
}) => {
  const account: Account = { layouts: [] };
  await openWindow(page, account, 'tabs&url=/home/~/drive');
  await dragDivider(page, 'home', 200);
  const width = await widthOf(page, 'home');
  await page.getByRole('button', { name: 'Add tab' }).click();
  await expect(page.getByRole('button', { name: 'Tab 2' })).toHaveAttribute(
    'aria-pressed',
    'true'
  );
  await saveLayout(page, 'Исследования');
  await expect(row(page, 'Исследования')).toContainText('2 tabs · 3 splits');

  const device = await browser.newContext();
  const other = await device.newPage();
  await openWindow(other, account, 'tabs&url=/mail');
  await other.getByRole('button', { name: 'Layouts' }).click();
  await row(other, 'Исследования').getByRole('button').first().click();
  await expect(other.getByRole('dialog')).toHaveCount(0);

  await expect(other.getByRole('button', { name: /^Tab / })).toHaveCount(2);
  await other.getByRole('button', { name: 'Tab 1' }).click();
  await expect(pane(other, 'drive')).toBeVisible();
  expect(Math.abs((await widthOf(other, 'home')) - width)).toBeLessThan(2);
  await device.close();
});

test('resizing splits keeps the reading position and the selection', async ({
  page,
}) => {
  await openWindow(page, { layouts: [] }, 'url=/home/~/drive');
  const line = pane(page, 'home').getByText('home line 40', { exact: true });
  await line.scrollIntoViewIfNeeded();
  await line.selectText();
  const before = await widthOf(page, 'home');

  await dragDivider(page, 'home', -150);

  expect(await widthOf(page, 'home')).toBeLessThan(before - 100);
  await expect(line).toBeInViewport();
  expect(await page.evaluate(() => getSelection()?.toString().trim())).toBe(
    'home line 40'
  );
});

test('a window without tabs opens the active tab and keeps the others when saving over', async ({
  page,
}) => {
  const account: Account = {
    layouts: [
      {
        id: '0197a000-0000-7000-8000-000000000001',
        name: 'Research',
        state: {
          activeTab: 1,
          tabs: [
            { title: 'Mail', url: '/mail', paneCount: 1, sizes: [] },
            {
              title: 'Work',
              url: '/home/~/drive',
              paneCount: 2,
              sizes: [[0.7, 0.3]],
            },
          ],
        },
      },
    ],
  };
  await openWindow(page, account, 'url=/mail');
  await page.getByRole('button', { name: 'Layouts' }).click();
  await expect(page.getByText('This window has no tabs')).toBeVisible();
  await row(page, 'Research').getByRole('button').first().click();
  await expect(pane(page, 'drive')).toBeVisible();
  const [home, drive] = [
    await widthOf(page, 'home'),
    await widthOf(page, 'drive'),
  ];
  expect(home / (home + drive)).toBeCloseTo(0.7, 1);

  await dragDivider(page, 'home', -200);
  await page.getByRole('button', { name: 'Layouts' }).click();
  await page.getByRole('button', { name: 'Actions for Research' }).click();
  await page.getByRole('menuitem', { name: 'Replace with current' }).click();

  await expect
    .poll(() => account.layouts[0]!.state.tabs[1]!.sizes[0]![0])
    .toBeLessThan(0.65);
  expect(account.layouts[0]!.state.tabs[0]!.url).toBe('/mail');
});

test('renames and deletes a layout, and refuses a name already used', async ({
  page,
}) => {
  const account: Account = { layouts: [] };
  // A phone-width window still fits the dialog and its actions.
  await page.setViewportSize({ width: 360, height: 640 });
  await openWindow(page, account, 'dark&url=/home');
  await saveLayout(page, 'Draft');

  const name = page.getByRole('textbox', { name: 'Name for the current' });
  await name.fill('draft');
  await expect(page.getByRole('alert')).toContainText('already exists');
  await expect(
    page.getByRole('button', { name: 'Save', exact: true })
  ).toBeDisabled();

  await page.getByRole('button', { name: 'Actions for Draft' }).click();
  await page.getByRole('menuitem', { name: 'Rename' }).click();
  await page.getByRole('textbox', { name: 'Layout name' }).fill('Final');
  await page.keyboard.press('Enter');
  await expect(row(page, 'Final')).toBeVisible();

  await page.getByRole('button', { name: 'Actions for Final' }).click();
  await page.getByRole('menuitem', { name: 'Delete' }).click();
  await page
    .getByRole('dialog', { name: 'Delete' })
    .getByRole('button', { name: 'Delete' })
    .click();
  await expect(page.getByText('No saved layouts yet.')).toBeVisible();
  expect(account.layouts).toHaveLength(0);
});

test('a failed refresh keeps the saved layouts and still saves', async ({
  page,
}) => {
  const account: Account = { layouts: [] };
  await openWindow(page, account, 'url=/home');
  await saveLayout(page, 'Research');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await page.route('**/user/workspace-layouts', (route) =>
    route.request().method() === 'GET'
      ? route.fulfill({ status: 400 })
      : route.fallback()
  );
  const refreshed = page.waitForResponse(
    (response) => response.status() === 400
  );
  await page.getByRole('button', { name: 'Layouts' }).click();
  await refreshed;
  await expect(row(page, 'Research')).toBeVisible();

  await page.getByRole('textbox', { name: 'Name for the current' }).fill('New');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect.poll(() => account.layouts.length).toBe(2);
});
