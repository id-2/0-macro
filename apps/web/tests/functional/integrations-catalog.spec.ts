import { expect, type Page, type Route, test } from '@playwright/test';
import type {
  CatalogApp,
  Connector,
} from '../../src/lib/service-clients/service-cognition/generated/schemas';
import type { Link } from '../../src/lib/service-clients/service-email/generated/schemas';

const USER_ID = 'macro|tester@example.test';

function app(
  slug: string,
  name: string,
  source: CatalogApp['source'] = 'macro'
): CatalogApp {
  return {
    key: `app/${slug}`,
    slug,
    name,
    description: `${name} in the vendor's own words.`,
    categories: ['Productivity'],
    products: [],
    availability: 'available',
    source,
  };
}

const INBOX = {
  id: 'link-1',
  email_address: 'tester@example.test',
  provider: 'GMAIL',
  is_own: true,
  is_primary: true,
  is_sync_active: true,
  needs_reauth: false,
  removing: false,
  sync_status: 'SYNCING',
} as Link;

type Backend = {
  connectors: Connector[] | 'fails';
  links: Link[] | 'fails' | 'pending';
  /** Lets the catalog's second page through. */
  releaseSecondPage: () => void;
  connects: string[];
};

/** Serves the page's reads, and records every connect it asks for. */
async function openCatalog(
  page: Page,
  options: Partial<Pick<Backend, 'connectors' | 'links'>> & {
    language?: 'en' | 'ru';
    width?: number;
  } = {}
): Promise<Backend> {
  let releaseSecondPage = () => {};
  const secondPage = new Promise<void>((resolve) => {
    releaseSecondPage = resolve;
  });
  const backend: Backend = {
    connectors: options.connectors ?? [],
    links: options.links ?? [],
    releaseSecondPage,
    connects: [],
  };
  await page.setViewportSize({ width: options.width ?? 1280, height: 900 });
  await page.addInitScript((language) => {
    localStorage.setItem('macro:login', 'true');
    localStorage.setItem('interface-language-v1', language);
  }, options.language ?? 'en');
  await page.routeWebSocket('**', (socket) => socket.close());
  const serve = async (route: Route) => {
    const request = route.request();
    const url = new URL(request.url());
    const path = url.pathname;
    if (request.resourceType() !== 'fetch' && request.resourceType() !== 'xhr')
      return url.hostname === '127.0.0.1' ? route.continue() : route.abort();
    if (path.endsWith('/user/legacy_user_permissions'))
      return route.fulfill({
        json: {
          userId: USER_ID,
          email: 'tester@example.test',
          permissions: [],
          tutorialComplete: true,
        },
      });
    if (path.endsWith('/connectors/catalog')) {
      if (!url.searchParams.has('cursor'))
        return route.fulfill({
          json: { apps: [app('trello', 'Trello')], nextCursor: 'two' },
        });
      await secondPage;
      return route.fulfill({
        json: { apps: [app('airtable', 'Airtable', 'nango')] },
      });
    }
    if (path.endsWith('/connect')) {
      backend.connects.push(path);
      return route.fulfill({ status: 500, json: {} });
    }
    if (path.endsWith('/connectors'))
      return backend.connectors === 'fails'
        ? route.fulfill({ status: 403, json: {} })
        : route.fulfill({ json: backend.connectors });
    if (path.endsWith('/email/links') || path.endsWith('/links')) {
      if (backend.links === 'pending') return;
      return backend.links === 'fails'
        ? route.fulfill({ status: 403, json: {} })
        : route.fulfill({ json: { links: backend.links } });
    }
    return route.fulfill({ status: 404, json: {} });
  };
  await page.route('**/*', serve);
  await page.goto('/tests/functional/integrations-catalog/index.html', {
    waitUntil: 'commit',
  });
  await expect(page.getByRole('table')).toBeVisible();
  return backend;
}

const row = (page: Page, name: string) =>
  page.getByRole('row').filter({ hasText: name });

test('explains an app before connecting it, and connects only from there', async ({
  page,
}) => {
  const backend = await openCatalog(page);
  const connect = page.getByRole('button', { name: 'Connect Trello' });
  await connect.click();

  const details = page.getByRole('dialog', { name: 'Trello' });
  await expect(details.getByText('Access and permissions')).toBeVisible();
  await expect(details.getByText('If you disconnect')).toBeVisible();
  expect(backend.connects).toEqual([]);

  // Backing out returns the keyboard to the button that opened it.
  await page.keyboard.press('Escape');
  await expect(details).toHaveCount(0);
  await expect(connect).toBeFocused();

  await page.keyboard.press('Enter');
  await details.getByRole('button', { name: 'Connect Trello' }).click();
  await expect.poll(() => backend.connects.length).toBe(1);
});

test('keeps saying the catalog is partial until its last page is in', async ({
  page,
}) => {
  const backend = await openCatalog(page);
  const progress = page.getByText('1 app shown, loading more…');
  // The short list has its end in view, which asks for the second page.
  await expect(progress).toBeAttached();
  backend.releaseSecondPage();
  await expect(row(page, 'Airtable')).toBeVisible();
  await expect(
    page.getByText('The catalog is fully loaded. Apps listed: 2.')
  ).toBeAttached();
  await expect(page.getByRole('button', { name: 'Load more' })).toHaveCount(0);
});

test('says which third party would handle an app before connecting it', async ({
  page,
}) => {
  const backend = await openCatalog(page);
  backend.releaseSecondPage();
  await page.getByRole('button', { name: 'Connect Airtable' }).click();
  const details = page.getByRole('dialog', { name: 'Airtable' });
  await expect(details.getByRole('note')).toContainText('Nango');
  expect(backend.connects).toEqual([]);
  await details.getByRole('button', { name: 'Connect Airtable' }).click();
  await expect.poll(() => backend.connects.length).toBe(1);
});

test('never calls a connection it could not check disconnected', async ({
  page,
}) => {
  await openCatalog(page, { connectors: 'fails', links: 'fails' });
  for (const name of ['GitHub', 'Gmail']) {
    await expect(row(page, name).getByText('Unknown').last()).toBeVisible();
    await expect(
      row(page, name).getByRole('button', { name: /^Connect/ })
    ).toHaveCount(0);
  }
  await expect(
    page.getByRole('button', { name: 'Retry', exact: true })
  ).toBeVisible();
});

test('lets a failed inbox read be retried when the other reads worked', async ({
  page,
}) => {
  const backend = await openCatalog(page, { links: 'fails' });
  const gmail = row(page, 'Gmail');
  await expect(gmail.getByText('Unknown').last()).toBeVisible();
  backend.links = [INBOX];
  await gmail.getByRole('button', { name: 'Retry: Gmail' }).click();
  await expect(gmail).toContainText('tester@example.test');
});

test('offers no connecting while an inbox is still being checked', async ({
  page,
}) => {
  await openCatalog(page, { links: 'pending' });
  await expect(row(page, 'Gmail').getByText('Checking…').last()).toBeVisible();
  await expect(
    row(page, 'Gmail').getByRole('button', { name: /^Connect/ })
  ).toHaveCount(0);
});

test('shows the connected address and what its sync is doing', async ({
  page,
}) => {
  await openCatalog(page, { links: [INBOX] });
  await expect(
    row(page, 'Gmail').getByText('Connected · Syncing').last()
  ).toBeVisible();
  await expect(row(page, 'Gmail')).toContainText('tester@example.test');
});

for (const width of [390, 1280]) {
  test(`shows Russian names, statuses and actions whole at ${width}px`, async ({
    page,
  }) => {
    await openCatalog(page, { language: 'ru', width });
    await expect(row(page, 'Trello')).toBeVisible();
    const cut = await page.getByRole('table').evaluate((table) =>
      [...table.querySelectorAll<HTMLElement>('span, button, p')]
        .filter((element) => element.scrollWidth > element.clientWidth + 1)
        .filter((element) => getComputedStyle(element).overflow !== 'visible')
        .filter((element) => !element.classList.contains('sr-only'))
        .map((element) => element.textContent)
    );
    expect(cut).toEqual([]);
    const overflow = await page
      .getByRole('table')
      .evaluate((table) =>
        [...table.querySelectorAll<HTMLElement>('button')]
          .filter(
            (button) => button.getBoundingClientRect().right > window.innerWidth
          )
          .map((button) => button.textContent)
      );
    expect(overflow).toEqual([]);
    const filters = page.getByRole('radiogroup');
    expect(
      await filters.evaluate((group) => group.scrollWidth - group.clientWidth)
    ).toBeLessThanOrEqual(1);
  });
}
