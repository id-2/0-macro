import path from 'node:path';
import { type Browser, chromium, expect, type Page } from '@playwright/test';
import availability from '../seo/availability.json';
import { verifyDemo } from './verifyDemo';
import { verifyProductPages } from './verifyProductPages';

const WHITE = 'rgb(255, 255, 255)';
const BLACK = 'rgb(0, 0, 0)';

/** Verify the prerendered homepage keeps its first paint while becoming interactive. */
export async function verifyHomepage(
  directory: string,
  browserType: typeof chromium = chromium
): Promise<void> {
  const server = Bun.serve({
    hostname: '127.0.0.1',
    port: 0,
    async fetch(request) {
      const pathname = decodeURIComponent(new URL(request.url).pathname);
      let filename = path.resolve(
        directory,
        `.${pathname === '/' ? '/index.html' : pathname}`
      );
      if (!filename.startsWith(`${directory}/`))
        return new Response(null, { status: 404 });
      if (!path.extname(filename)) filename = path.join(filename, 'index.html');
      const file = Bun.file(filename);
      return (await file.exists())
        ? new Response(file)
        : new Response(null, { status: 404 });
    },
  });
  let browser: Browser | undefined;
  try {
    browser = await browserType.launch();
    const origin = `http://127.0.0.1:${server.port}`;
    if (browserType === chromium) await verifyDemo(browser, origin);
    // The light page is the default whatever the operating system asks for.
    for (const [viewport, colorScheme] of [
      [{ width: 1440, height: 1000 }, 'dark'],
      [{ width: 390, height: 844 }, 'light'],
    ] as const) {
      const label = `${browserType.name()} ${viewport.width}×${viewport.height} ${colorScheme}`;
      const isPhone = viewport.width < 768;
      const { page, errors, releaseScripts } = await openHeld(browser, origin, {
        viewport,
        colorScheme,
        isMobile: isPhone,
        hasTouch: isPhone,
      });
      try {
        const headingLocator = page.locator('.rx-hero h1');
        await headingLocator.waitFor({ state: 'visible' });
        // WebKit's fonts.ready can wait for the load event, which our held
        // module scripts deliberately prevent. Load the first-paint fonts directly.
        await page.evaluate(() =>
          Promise.all([
            document.fonts.load('32px "Inter Variable"'),
            document.fonts.load('32px "Inter Variable"', 'Одно'),
          ])
        );
        const heading = await headingLocator.elementHandle();
        if (!heading) throw new Error(`Homepage has no SSR heading (${label})`);
        const before = await heading.boundingBox();
        const initialText = await heading.textContent();
        await expect(page.locator('html')).toHaveAttribute('lang', 'ru');
        await expect(page.locator('body')).toHaveCSS('background-color', WHITE);
        await expect(page.locator('.rx-home')).toHaveCSS(
          'background-color',
          WHITE
        );
        await expect(headingLocator).toHaveCSS('font-family', /Inter Variable/);
        // Section styles must also be linked before hydration.
        await expect(page.locator('.rx-bento .rx-tile')).toHaveCount(5);
        await expect(page.locator('.rx-bento')).toHaveCSS('display', 'grid');

        releaseScripts();
        await page.waitForLoadState('load');
        await page.waitForSelector('#root[data-public-ready="true"]', {
          state: 'attached',
          timeout: 10000,
        });
        if (errors.length)
          throw new Error(
            `Homepage hydration failed (${label}): ${errors.join('; ')}`
          );
        await page.evaluate(async () => {
          await document.fonts.ready;
          await new Promise<void>((resolve) =>
            requestAnimationFrame(() => requestAnimationFrame(() => resolve()))
          );
        });
        if (!(await heading.evaluate((element) => element.isConnected)))
          throw new Error(
            `Homepage replaced its first-painted heading during hydration (${label})`
          );
        if ((await heading.textContent()) !== initialText)
          throw new Error(
            `Homepage changed heading text during hydration (${label})`
          );
        const after = await heading.boundingBox();
        if (
          !before ||
          !after ||
          (['x', 'y', 'width', 'height'] as const).some(
            (key) => Math.abs(before[key] - after[key]) > 1
          )
        )
          throw new Error(
            `Homepage heading moved during hydration (${label}): ${JSON.stringify({ before, after })}`
          );
        await heading.dispose();

        // The code sample and the menus respond once hydrated.
        if (availability.mcp) {
          await page.getByRole('button', { name: 'MCP', exact: true }).click();
          await expect(page.getByText('claude mcp add')).toBeVisible();
        }
        const navigation = page.getByRole('navigation', {
          name: 'Основная навигация',
        });
        if (isPhone)
          await page.getByRole('button', { name: 'Открыть меню' }).click();
        await navigation.getByRole('button', { name: 'Продукт' }).click();
        const mail = navigation.getByRole('link', { name: /^Почта/ });
        await expect(mail).toBeVisible();
        const overflow = await page
          .locator('#app-scroll-root')
          .evaluate((scroller) => scroller.scrollWidth > scroller.clientWidth);
        expect(overflow, `${label}: no horizontal overflow`).toBe(false);
        await mail.click();
        await expect(page).toHaveURL(`${origin}/email`);
        await verifySignupNavigation(page, origin);
        if (errors.length)
          throw new Error(`Homepage failed (${label}): ${errors.join('; ')}`);
        console.log(
          `[prerender] Homepage ${label}: SSR content, hydration, menus and signup routing verified`
        );
      } finally {
        releaseScripts();
        await page.close();
      }
    }
    await verifyStoredDarkPalette(browser, origin);
    await verifyDocumentation(browser, origin);
    if (browserType === chromium) await verifyProductPages(browser, origin);
  } finally {
    await browser?.close();
    server.stop(true);
  }
}

/**
 * Open the home page and hold its scripts until the server-rendered page has
 * painted. This makes the comparisons deterministic even on a fast machine.
 */
async function openHeld(
  browser: Browser,
  origin: string,
  options: Parameters<Browser['newPage']>[0],
  prepare?: (page: Page) => Promise<void>
) {
  const page = await browser.newPage({ reducedMotion: 'reduce', ...options });
  page.setDefaultTimeout(15000);
  let releaseScripts!: () => void;
  const scriptsReady = new Promise<void>((resolve) => {
    releaseScripts = resolve;
  });
  await page.route('**/*', async (route) => {
    if (new URL(route.request().url()).origin !== origin) {
      await route.abort();
      return;
    }
    if (route.request().resourceType() === 'script') await scriptsReady;
    await route.continue();
  });
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));
  page.on('console', (message) => {
    if (
      /hydration mismatch|Unable to initialize the public website/i.test(
        message.text()
      )
    )
      errors.push(message.text());
  });
  await prepare?.(page);
  await page.goto(origin, { waitUntil: 'commit' });
  return { page, errors, releaseScripts };
}

/**
 * A visitor who chose the dark palette gets it on the first paint of the
 * light prerendered page, keeps it through hydration, and can switch back.
 */
async function verifyStoredDarkPalette(
  browser: Browser,
  origin: string
): Promise<void> {
  const { page, releaseScripts } = await openHeld(
    browser,
    origin,
    // The operating system asks for light; only the stored choice counts.
    { viewport: { width: 1440, height: 1000 }, colorScheme: 'light' },
    async (page) => {
      await page.addInitScript(() => {
        if (!localStorage.getItem('macro-site-palette'))
          localStorage.setItem('macro-site-palette', 'dark');
      });
    }
  );
  try {
    const home = page.locator('.rx-home');
    await home.waitFor({ state: 'visible' });
    await expect(home).toHaveCSS('background-color', BLACK);
    releaseScripts();
    await page.waitForSelector('#root[data-public-ready="true"]', {
      state: 'attached',
    });
    await expect(home).toHaveCSS('background-color', BLACK);
    await page.getByRole('button', { name: 'Светлая тема' }).click();
    await expect(home).toHaveCSS('background-color', WHITE);
    expect(
      await page.evaluate(() => localStorage.getItem('macro-site-palette'))
    ).toBe('cream');
    console.log(
      '[prerender] Homepage dark palette: first paint, hydration and theme switch'
    );
  } finally {
    releaseScripts();
    await page.close();
  }
}

/** The documentation answers a plain question and keeps its menu in step. */
async function verifyDocumentation(
  browser: Browser,
  origin: string
): Promise<void> {
  const page = await browser.newPage({
    viewport: { width: 1440, height: 1000 },
    reducedMotion: 'reduce',
  });
  page.setDefaultTimeout(15000);
  try {
    await page.goto(`${origin}/docs`, { waitUntil: 'load' });
    await page
      .getByRole('searchbox', { name: 'Поиск по документации' })
      .fill('как пригласить команду');
    await page
      .locator('.rx-search-result')
      .filter({ hasText: 'Команда и права' })
      .click();
    await expect(page).toHaveURL(`${origin}/docs/account/teams`);
    await expect(page.locator('h1')).toHaveText('Команда и права');
    const menu = page.getByRole('navigation', { name: 'Разделы документации' });
    await expect(menu.locator('[aria-current="page"]')).toHaveText(
      'Команда и права'
    );
    await expect(menu.locator('details[open]')).toHaveCount(1);
    // Links to the former place of a guide continue to its page.
    await page.goto(`${origin}/tasks#guide`, { waitUntil: 'load' });
    await expect(page).toHaveURL(`${origin}/docs/product/tasks`);
    console.log(
      '[prerender] Documentation: search, section menu and old guide links verified'
    );
  } finally {
    await page.close();
  }
}

async function verifySignupNavigation(
  page: Page,
  origin: string
): Promise<void> {
  // App signup belongs to a separate application. A URL change alone
  // can pass while the website router renders an empty shell.
  await page.route(`${origin}/app/signup`, (route) =>
    route.fulfill({
      contentType: 'text/html',
      body: '<h1>Signup application</h1>',
    })
  );
  const signupUrl = `${origin}/app/signup`;
  for (const selector of ['[data-cta="hero"]', '.rx-header-start']) {
    await page.goBack();
    const [response] = await Promise.all([
      page.waitForResponse(
        (response) =>
          response.url() === signupUrl &&
          response.request().isNavigationRequest()
      ),
      page.locator(selector).click(),
    ]);
    expect(response.ok()).toBe(true);
    await expect(page).toHaveURL(signupUrl);
    await expect(
      page.getByRole('heading', { name: 'Signup application' })
    ).toBeVisible();
  }
}
