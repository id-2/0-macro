import { expect, type Page, type Response, test } from '@playwright/test';
import { splitContainerSelector } from '../../src/lib/core/dom-selectors';
import { WRITES_ALLOWED } from './site';

const MENUS = {
  left: '[data-ui="sidebar-rail"]',
  top: '[data-ui="top-nav-bar"]',
} as const;

/**
 * Why a GraphQL response, streamed ones included, refuses the whole request or
 * one of its top fields. An error deeper down is an optional part the server
 * lets fail alone, such as the sender addresses of a mailbox to sign in again.
 */
function graphqlErrors(body: string): string[] {
  return body.split('\n').flatMap((line) => {
    try {
      const { data, errors } = JSON.parse(line) as {
        data?: unknown;
        errors?: { message?: string; path?: unknown[] }[];
      };
      return (errors ?? [])
        .filter(({ path }) => !data || (path ?? []).length <= 1)
        .map(({ message }) => message ?? 'unnamed error');
    } catch {
      return [];
    }
  });
}

/** Watches a page from before its first script: crashes and refused data. */
function watch(page: Page) {
  const crashes: string[] = [];
  const refused: string[] = [];
  const pending: Promise<void>[] = [];
  let answered = 0;

  async function read(response: Response, pathname: string) {
    let body: string;
    try {
      body = await response.text();
    } catch {
      return; // A request the app itself cancelled has no body to read.
    }
    if (response.status() !== 200) {
      refused.push(`${pathname}: HTTP ${response.status()}`);
    }
    refused.push(...graphqlErrors(body));
    answered += 1;
  }

  page.on('pageerror', (error) => crashes.push(error.message));
  page.on('response', (response) => {
    const { pathname } = new URL(response.url());
    if (!pathname.includes('/soup/graphql')) return;
    if (response.request().method() !== 'POST') return;
    pending.push(read(response, pathname));
  });
  async function expectNothingRefused() {
    await Promise.all(pending);
    expect(refused, 'refused data requests').toEqual([]);
  }
  return {
    expectNothingRefused,
    async expectData() {
      // An app that crashed while starting never asks for data: name the crash.
      await expect
        .poll(() => answered + crashes.length, { message: 'data answers' })
        .not.toBe(0);
      expect(crashes, 'uncaught errors').toEqual([]);
      await expectNothingRefused();
    },
    expectNoCrash() {
      expect(crashes, 'uncaught errors').toEqual([]);
    },
  };
}

async function openApp(page: Page, path: string) {
  await page.goto(`/app${path}`);
  await expect(page.locator(splitContainerSelector).first()).toBeVisible();
  await expect(page, 'the session was not accepted').not.toHaveURL(
    /\/app\/(welcome|signup|login)/
  );
}

// The release check compares this with what is live when it reads the report,
// so a run against the previous version cannot vouch for the new one.
test.beforeEach(async ({ request }, testInfo) => {
  const manifest = await request.get('/app/bundle-manifest.json');
  const { gitSha, bundleBuild } = (await manifest.json()) as {
    gitSha: string;
    bundleBuild: number;
  };
  testInfo.annotations.push({
    type: 'served-build',
    description: `${gitSha} ${bundleBuild}`,
  });
});

const created: string[] = [];

// Runs even after a test times out, and does not need its page.
test.afterEach(async ({ request }) => {
  for (const documentId of created.splice(0)) {
    for (const path of ['', '/permanent']) {
      const removed = await request.delete(
        `/dss/documents/${documentId}${path}`
      );
      expect(removed.status(), `delete document ${documentId} by hand`).toBe(
        200
      );
    }
  }
});

for (const position of ['left', 'top'] as const) {
  test(`starts with the menu at the ${position} and loads Home`, async ({
    page,
  }) => {
    // The menu's place is kept on the device, so this changes no account.
    await page.addInitScript((place) => {
      localStorage.setItem(
        'macro:sidebar:prefs',
        JSON.stringify({ version: 3, position: place, density: 'C' })
      );
    }, position);
    const seen = watch(page);

    await openApp(page, '/component/home');

    await expect(page.locator(MENUS[position])).toBeVisible();
    await expect(
      page.locator(MENUS[position === 'left' ? 'top' : 'left'])
    ).toHaveCount(0);
    await seen.expectData();
    seen.expectNoCrash();
  });
}

test('opens the document list', async ({ page }) => {
  const seen = watch(page);

  await openApp(page, '/drive');

  // A list that failed to load can look like an empty one, so an item has to show.
  await expect(
    page.locator('[data-drive-row-id], [data-drive-card-id]').first(),
    'an item in Drive; the account needs at least one'
  ).toBeVisible();
  await seen.expectNothingRefused();
  seen.expectNoCrash();
});

test('keeps what is typed into a new document', async ({ page, request }) => {
  test.skip(!WRITES_ALLOWED, 'writes data; set SITE_CHECK_WRITES=1');
  const seen = watch(page);
  const text = `Site check ${crypto.randomUUID()}`;
  const answer = await request.post('/dss/documents/create_markdown', {
    data: { documentName: text, markdown: '', skipHistory: true },
  });
  expect(answer.status(), `look for a leftover named "${text}"`).toBe(200);
  const { documentId } = (await answer.json()) as { documentId: string };
  created.push(documentId);

  await openApp(page, `/md/${documentId}`);
  const editor = page.getByRole('textbox', { name: 'Document content' });
  await editor.click();
  await page.keyboard.type(text);
  await expect(editor).toContainText(text);

  // The server has to hold the text before a reload can prove anything.
  await expect
    .poll(async () => {
      const saved = await request.get(`/dss/documents/${documentId}/markdown`);
      return saved.text();
    })
    .toContain(text);
  await page.reload();
  await expect(editor).toContainText(text);
  seen.expectNoCrash();
});
