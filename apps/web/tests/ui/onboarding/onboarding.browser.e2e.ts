import { expect, type Page, test } from '@playwright/test';
import { fixtureConnectorIcon } from '../../../src/features/onboarding/tests/connector-icons';
import {
  accentSwatch,
  expectLanded,
  fakeEvents,
  fakeWorld,
  heading,
  openFixture,
} from './fixture-page';

test('a new user signs up, connects everything, and finishes on Free', async ({
  page,
}) => {
  await openFixture(page, '/?view=signup', { viewer: null });

  await expect(heading(page, 'Создайте рабочее пространство')).toBeVisible();
  await accentSwatch(page, 'Коралловый').click();
  await expect(page.getByRole('radio', { name: 'Коралловый' })).toBeChecked();
  await page.getByRole('button', { name: 'Начать' }).click();
  await expect(
    heading(page, 'Рабочее пространство, которому можно доверять.')
  ).toBeVisible();
  await page.getByRole('button', { name: 'Продолжить' }).click();

  // Google sign-up leaves the page; the account exists when it returns.
  await page.getByRole('button', { name: 'Продолжить с Google' }).click();
  await expect(heading(page, /Подключите рабочую/)).toBeVisible();
  expect((await fakeWorld(page)).accent).toBe('#f77d67');

  // Inbox OAuth is a full-page round-trip back into the same step.
  await page
    .getByRole('button', { name: 'Импортировать рабочую почту' })
    .click();
  await expect(page.getByText('ada@acme.com')).toBeVisible();
  await page.getByRole('button', { name: 'Продолжить' }).click();

  await expect(heading(page, /Добавьте личную/)).toBeVisible();
  await page.getByRole('button', { name: 'Пропустить пока' }).click();

  await expect(heading(page, 'Connect your tools.')).toBeVisible();
  await page.getByLabel('Поиск интеграций и MCP').fill('lin');
  await expect(page.getByRole('button', { name: /Notion/ })).toHaveCount(0);
  await page.getByRole('button', { name: 'Connect Linear' }).click();
  await expect(
    page.getByRole('button', { name: 'Connected to Linear' })
  ).toBeVisible();
  await page.getByRole('button', { name: 'Continue' }).click();

  await expect(heading(page, 'Built for teams.')).toBeVisible();
  await expect(page.locator('#team-name')).toHaveValue('Acme');
  await expect(page.getByLabel('Teammate 1 email')).toHaveValue(
    'grace@acme.com'
  );
  await page
    .getByRole('button', { name: 'Создать команду и пригласить 2' })
    .click();
  await expect(page.getByText("You're on Acme")).toBeVisible();
  await page.getByRole('button', { name: 'Copy invite link' }).click();
  await expect
    .poll(async () => (await fakeEvents(page)).map((e) => e.data))
    .toContainEqual({ action: 'invite_link_copied' });
  await page.getByRole('button', { name: 'Continue' }).click();

  // No features, trial, or Pro screen: the team step finishes onboarding free.
  await expect(
    heading(page, 'Which features do you want to try first?')
  ).toHaveCount(0);
  await expect(heading(page, 'Free Claude & GPT for 30 days.')).toHaveCount(0);
  await expectLanded(page, 'Entered Rox at /home');
  const world = await fakeWorld(page);
  expect(world.viewer).toMatchObject({
    tutorialComplete: true,
    licensed: false,
  });
  // The team the viewer created is their own.
  expect(world.teams).toEqual([{ name: 'Acme', ownerId: world.viewer?.id }]);
  expect(world.connectors).toEqual([{ slug: 'linear', status: 'connected' }]);
  expect(await fakeEvents(page)).toContainEqual({
    event: 'onboarding_v4_completed',
    data: expect.objectContaining({ plan: 'free' }),
  });
});

test('a deep link survives the inbox OAuth round-trip', async ({ page }) => {
  await openFixture(page, '/?view=flow&next=/channel/launch');
  await page.getByRole('button', { name: 'Начать' }).click();
  await page.getByRole('button', { name: 'Продолжить' }).click();

  await page
    .getByRole('button', { name: 'Импортировать рабочую почту' })
    .click();
  await expect(page.getByText('ada@acme.com')).toBeVisible();
  expect(new URL(page.url()).searchParams.get('next')).toBeNull();

  await page.getByRole('button', { name: 'Продолжить' }).click();
  await page.getByRole('button', { name: 'Пропустить пока' }).click();
  await page.getByRole('button', { name: 'Continue' }).click();
  // A work domain must create its team; there is no Skip on this step.
  await page
    .getByRole('button', { name: 'Создать команду и пригласить 2' })
    .click();
  await page.getByRole('button', { name: 'Continue' }).click();

  await expectLanded(page, 'Entered Rox at /channel/launch');
});

test('a removed step link resumes at the team step without a Pro screen', async ({
  page,
}) => {
  await openFixture(page, '/?view=flow&step=plan', {
    emailAccounts: [
      {
        address: 'ada@acme.com',
        isPrimary: true,
        ownerId: 'macro|ada@acme.com',
      },
    ],
  });
  await expect(heading(page, 'Built for teams.')).toBeVisible();
  await expect(heading(page, 'Free Claude & GPT for 30 days.')).toHaveCount(0);
  await expect(heading(page, 'Get more with Pro.')).toHaveCount(0);

  await page.evaluate(() => {
    localStorage.setItem(
      'onboarding-flow-step',
      JSON.stringify({ user: 'macro|ada@acme.com', step: 'plan' })
    );
  });
  await page.reload();
  await expect(heading(page, 'Built for teams.')).toBeVisible();

  await page.getByRole('button', { name: 'Back to previous step' }).click();
  await expect(heading(page, 'Connect your tools.')).toBeVisible();
});

test('a work-email link shows the inbox that is already connected', async ({
  page,
}) => {
  await openFixture(page, '/?view=flow&step=work', {
    emailAccounts: [
      {
        address: 'ada@acme.com',
        isPrimary: true,
        ownerId: 'macro|ada@acme.com',
      },
    ],
  });
  await expect(heading(page, /Подключите рабочую/)).toBeVisible();
  await expect(page.getByText('Рабочая почта подключена')).toBeVisible();
  await expect(page.getByText('ada@acme.com')).toBeVisible();
});

test('an unknown step link starts at welcome', async ({ page }) => {
  await openFixture(page, '/?view=flow&step=not-a-step');
  await expect(heading(page, 'Создайте рабочее пространство')).toBeVisible();
});

// Screenshots for the change's proof page, when PROOF_DIR is set.
async function proofShot(page: Page, name: string) {
  const directory = process.env.PROOF_DIR;
  if (!directory) return;
  await page.evaluate(() => document.fonts.ready);
  await page.screenshot({
    animations: 'disabled',
    path: `${directory}/${name}.png`,
  });
}

/** Every page heading the document shows from its first load on. */
async function recordHeadings(page: Page) {
  await page.addInitScript(() => {
    const seen: string[] = [];
    Object.assign(window, { seenHeadings: seen });
    new MutationObserver(() => {
      for (const element of document.querySelectorAll('h1')) {
        const text = element.textContent?.trim();
        if (text && !seen.includes(text)) seen.push(text);
      }
    }).observe(document, {
      childList: true,
      subtree: true,
      characterData: true,
    });
  });
  return () =>
    page.evaluate(
      () => (window as unknown as { seenHeadings: string[] }).seenHeadings
    );
}

test('someone who joined a team is welcomed to it, never to workspace creation', async ({
  page,
}) => {
  const seenHeadings = await recordHeadings(page);
  // The team list arrives after the rest of the flow, as a fresh read does.
  await openFixture(page, '/?view=flow&teamsLatency=800', {
    teams: [{ name: 'Northwind', ownerId: 'macro|owner@example.com' }],
  });

  await expect(heading(page, 'Добро пожаловать в Northwind')).toBeVisible();
  await expect(
    page.getByText(
      'Выберите акцентный цвет. Дальше вы подключите свои аккаунты и инструменты.'
    )
  ).toBeVisible();
  await expect(page.getByText(/пригласите коллег/)).toHaveCount(0);
  expect(await seenHeadings()).toEqual(['Добро пожаловать в Northwind']);
  await proofShot(page, 'teammate-welcome-desktop');
  await page.setViewportSize({ width: 390, height: 844 });
  await proofShot(page, 'teammate-welcome-phone');

  await page.getByRole('button', { name: 'Начать' }).click();
  await expect(
    heading(page, 'Рабочее пространство, которому можно доверять.')
  ).toBeVisible();
});

test('a long team name wraps inside a phone screen', async ({ page }) => {
  const name = 'Northwindtradingcompanyinternational';
  await page.setViewportSize({ width: 390, height: 844 });
  await openFixture(page, '/?view=flow', {
    teams: [{ name, ownerId: 'macro|owner@example.com' }],
  });
  const welcome = heading(page, `Добро пожаловать в ${name}`);
  await expect(welcome).toBeVisible();
  const fit = await welcome.evaluate((element) => {
    const box = element.getBoundingClientRect();
    return {
      overflows: element.scrollWidth > element.clientWidth,
      left: box.left,
      right: box.right,
      viewport: window.innerWidth,
    };
  });
  expect(fit.overflows).toBe(false);
  expect(fit.left).toBeGreaterThanOrEqual(0);
  expect(fit.right).toBeLessThanOrEqual(fit.viewport);
  await proofShot(page, 'teammate-long-name-phone');
});

test('a team list that cannot be read promises neither a team nor a workspace', async ({
  page,
}) => {
  const seenHeadings = await recordHeadings(page);
  // Offline, or the read failed: the viewer may have joined a team.
  await openFixture(page, '/?view=flow&teamsLatency=800', {
    teams: [{ name: 'Northwind', ownerId: 'macro|owner@example.com' }],
    failures: { teams: 'Offline' },
  });
  await expect(heading(page, 'Добро пожаловать в Rox')).toBeVisible();
  await expect(
    page.getByText(
      'Выберите акцентный цвет. Дальше вы подключите свои аккаунты и инструменты.'
    )
  ).toBeVisible();
  expect(await seenHeadings()).toEqual(['Добро пожаловать в Rox']);
  await proofShot(page, 'unread-teams-welcome-desktop');
});

test('a new user without a team still creates a workspace', async ({
  page,
}) => {
  await openFixture(page, '/?view=flow&teamsLatency=800');
  await expect(heading(page, 'Создайте рабочее пространство')).toBeVisible();
  await expect(
    page.getByText(
      'Выберите цвет рабочего пространства. Дальше вы подключите аккаунты и пригласите коллег.'
    )
  ).toBeVisible();
  await proofShot(page, 'new-user-welcome-desktop');
});

test('a legacy checkout return cannot open a Pro or trial screen', async ({
  page,
}) => {
  await openFixture(page, '/?view=flow&subscriptionSuccess=true&type=premium');
  await expect(heading(page, 'Создайте рабочее пространство')).toBeVisible();
  await expect(heading(page, 'Your workspace is ready.')).toHaveCount(0);
  await expect(heading(page, 'Get more with Pro.')).toHaveCount(0);
  await expect(heading(page, 'Free Claude & GPT for 30 days.')).toHaveCount(0);
  await expect(
    page.getByRole('button', { name: 'Start 30 day trial' })
  ).toHaveCount(0);
});

test('an existing team member just confirms and starts on Free', async ({
  page,
}) => {
  await openFixture(page, '/?view=flow', {
    teams: [{ name: 'Acme', ownerId: 'macro|owner@example.com' }],
  });
  await page.evaluate(() => {
    localStorage.setItem(
      'onboarding-flow-step',
      JSON.stringify({ user: 'macro|ada@acme.com', step: 'team' })
    );
  });
  await page.reload();
  await expect(page.getByText("You're on Acme")).toBeVisible();
  await page.getByRole('button', { name: 'Continue' }).click();
  await expectLanded(page, 'Entered Rox at /home');
  const world = await fakeWorld(page);
  expect(world.record.status).toBe('completed');
  expect(world.viewer?.licensed).toBe(false);
  expect(await fakeEvents(page)).toContainEqual({
    event: 'onboarding_v4_completed',
    data: expect.objectContaining({ plan: 'free' }),
  });
});

test('a personal address refers friends instead of creating a team', async ({
  page,
}) => {
  await openFixture(page, '/?view=flow', {
    record: { status: 'active', suggestedTeamDomain: undefined },
  });
  await page.evaluate(() => {
    localStorage.setItem(
      'onboarding-flow-step',
      JSON.stringify({ user: 'macro|ada@acme.com', step: 'team' })
    );
  });
  await page.reload();
  await expect(heading(page, 'Пригласите друзей.')).toBeVisible();
  await expect(page.getByText('Workspace name')).toHaveCount(0);
  await page
    .getByRole('button', { name: 'Скопировать реферальную ссылку' })
    .click();
  await page.getByLabel('Друг 1 email').fill('grace@example.com');
  await page.getByRole('button', { name: 'Отправить приглашения: 1' }).click();
  await expectLanded(page, 'Entered Rox at /home');
  const world = await fakeWorld(page);
  expect(world.teams).toEqual([]);
  expect((await fakeEvents(page)).map((e) => e.data)).toEqual(
    expect.arrayContaining([
      { action: 'referral_link_copied' },
      { action: 'referrals_sent', invites_sent: 1 },
    ])
  );
});

test('staff can bypass onboarding from any step', async ({ page }) => {
  await openFixture(page, '/?view=flow', {
    viewer: {
      id: 'macro|wolf@rox.one',
      email: 'wolf@rox.one',
      tutorialComplete: false,
      licensed: false,
    },
  });
  await expect(heading(page, 'Создайте рабочее пространство')).toBeVisible();
  await page.getByRole('button', { name: 'Bypass' }).click();
  await expectLanded(page, 'Entered Rox at /home');
  expect((await fakeWorld(page)).record.status).toBe('completed');
});

test('a finished user is sent straight into the app', async ({ page }) => {
  await openFixture(page, '/?view=flow&next=/md/doc', {
    viewer: {
      id: 'macro|ada@acme.com',
      email: 'ada@acme.com',
      tutorialComplete: true,
      licensed: false,
    },
  });
  await expectLanded(page, 'Entered Rox at /md/doc');
});

test.describe('with motion', () => {
  test.use({ contextOptions: { reducedMotion: 'no-preference' } });

  test('a click lands as soon as the next slide appears, not after its animation', async ({
    page,
  }) => {
    await openFixture(page, '/?view=signup', { viewer: null });
    const steps: [string, string | RegExp][] = [
      ['Начать', 'Рабочее пространство, которому можно доверять.'],
      ['Продолжить', /Продолжите с рабочей/],
    ];
    await expect(heading(page, 'Создайте рабочее пространство')).toBeVisible();
    for (const [button, next] of steps) {
      // A person clicks once the slide is visible, well before its flight ends.
      await page.waitForTimeout(400);
      const box = await page
        .getByRole('button', { name: button })
        .last()
        .boundingBox();
      if (!box) throw new Error(`${button} is not on screen`);
      await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
      await expect(heading(page, next)).toBeVisible({ timeout: 1_000 });
    }
  });

  test('the story handoffs finish and leave the next step interactive', async ({
    page,
  }) => {
    await openFixture(page, '/?view=flow');
    await page.getByRole('button', { name: 'Начать' }).click();
    await expect(
      heading(page, 'Рабочее пространство, которому можно доверять.')
    ).toBeVisible();
    await page.getByRole('button', { name: 'Продолжить' }).click();
    await expect(
      page.getByRole('button', { name: 'Импортировать рабочую почту' })
    ).toBeEnabled();
    await expect(page.locator('[inert]')).toHaveCount(0);
  });
});

test.describe('on a phone-sized screen', () => {
  test.use({ viewport: { width: 390, height: 780 }, hasTouch: true });

  test('the steps fit without horizontal scrolling', async ({ page }) => {
    await openFixture(page, '/?view=flow');
    for (const next of ['Начать', 'Продолжить']) {
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - window.innerWidth
      );
      expect(overflow).toBeLessThanOrEqual(0);
      await page.getByRole('button', { name: next }).click();
    }
    await expect(heading(page, /Подключите рабочую/)).toBeVisible();
  });
});

for (const width of [1440, 390]) {
  for (const theme of ['cream', 'dark'] as const) {
    test(`${theme} onboarding stays readable across all steps at ${width}px`, async ({
      page,
    }) => {
      await page.setViewportSize({ width, height: 900 });
      await openFixture(page, `/?view=flow&theme=${theme}`);
      const background =
        theme === 'cream' ? 'rgb(245, 241, 232)' : 'rgb(0, 0, 0)';
      const ink = theme === 'cream' ? 'rgb(0, 0, 0)' : 'rgb(255, 255, 255)';
      for (const step of [
        'welcome',
        'security',
        'work',
        'personal',
        'tools',
        'team',
      ]) {
        await page.evaluate((step) => {
          localStorage.setItem(
            'onboarding-flow-step',
            JSON.stringify({ user: 'macro|ada@acme.com', step })
          );
        }, step);
        await page.reload();
        await expect(page.locator('.onboarding-flow')).toHaveCSS(
          'background-color',
          background
        );
        await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
        await expect(page.getByRole('heading', { level: 1 })).toHaveCSS(
          'color',
          ink
        );
        expect(
          await page.evaluate(
            () => document.documentElement.scrollWidth <= innerWidth
          )
        ).toBe(true);
      }
      // The explicit palette also survives a simulated Google redirect that drops query params.
      await page.evaluate(() =>
        localStorage.setItem(
          'onboarding-flow-step',
          JSON.stringify({ user: 'macro|ada@acme.com', step: 'work' })
        )
      );
      await page.reload();
      await page
        .getByRole('button', { name: 'Импортировать рабочую почту' })
        .click();
      await expect(page.getByText('ada@acme.com')).toBeVisible();
      await expect(page.locator('.onboarding-flow')).toHaveCSS(
        'background-color',
        background
      );
    });
  }
}

test('system theme changes keep the current onboarding step and selected accent', async ({
  page,
}) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await openFixture(page, '/?view=flow');
  await accentSwatch(page, 'Коралловый').click();
  await page.getByRole('button', { name: 'Начать' }).click();
  await page.emulateMedia({ colorScheme: 'light' });
  await expect(
    heading(page, 'Рабочее пространство, которому можно доверять.')
  ).toBeVisible();
  await expect(page.locator('.onboarding-flow')).toHaveCSS(
    'background-color',
    'rgb(245, 241, 232)'
  );
  expect((await fakeWorld(page)).accent).toBe('#f77d67');
  await page.emulateMedia({ colorScheme: 'dark' });
  await expect(
    heading(page, 'Рабочее пространство, которому можно доверять.')
  ).toBeVisible();
  await expect(page.locator('.onboarding-flow')).toHaveCSS(
    'background-color',
    'rgb(0, 0, 0)'
  );
});

test('tools keep Drive and Sheets, hide excluded Google apps and preserve native connections', async ({
  page,
}, testInfo) => {
  await openFixture(page, '/?view=flow&theme=cream', {
    catalog: [
      ['gmail', 'Gmail'],
      ['google_sheets', 'Google Sheets'],
      ['google_drive', 'Google Drive'],
      ['google_calendar', 'Google Calendar'],
      ['linear', 'Linear'],
      ['notion', 'Notion'],
      ['mysql', 'MySQL'],
      ['supabase', 'Supabase'],
      ['quickbooks', 'QuickBooks'],
      ['stripe', 'Stripe'],
      ['posthog', 'PostHog'],
      ['github', 'GitHub'],
      ['figma', 'Figma'],
      ['intercom', 'Intercom'],
      ['hubspot', 'HubSpot'],
      ['airtable_oauth', 'Airtable'],
      ['xero_accounting_api', 'Xero'],
      ['shopify', 'Shopify'],
      ['mailchimp', 'Mailchimp'],
      ['zendesk', 'Zendesk'],
      ['calendly_v2', 'Calendly'],
      ['asana', 'Asana'],
      ['trello', 'Trello'],
      ['slack', 'Slack'],
      ['linear', 'Linear'],
    ].map(([slug, name]) => ({
      slug,
      name,
      iconUrl: fixtureConnectorIcon(slug),
    })),
    connectors: [{ slug: 'linear', status: 'connected' }],
  });
  await page.evaluate(() =>
    localStorage.setItem(
      'onboarding-flow-step',
      JSON.stringify({ user: 'macro|ada@acme.com', step: 'tools' })
    )
  );
  await page.reload();
  await expect(heading(page, 'Connect your tools.')).toBeVisible();
  for (const name of ['Gmail', 'Google Calendar']) {
    await expect(
      page.getByRole('button', { name: `Connect ${name}`, exact: true })
    ).toHaveCount(0);
  }
  await expect(
    page.getByRole('button', { name: 'Connected to Linear' })
  ).toBeDisabled();
  await expect(
    page.getByRole('button', { name: 'Connect Notion' })
  ).toBeEnabled();
  const cards = page
    .getByRole('region', { name: 'Доступные интеграции' })
    .getByRole('button');
  await expect(cards).toHaveCount(22);
  expect(
    await cards.evaluateAll((buttons) =>
      buttons.map((button) => button.getAttribute('aria-label'))
    )
  ).toEqual([
    'Connected to Linear',
    'Connect Notion',
    'Connect Slack',
    'Connect PostHog',
    'Connect Stripe',
    'Connect GitHub',
    'Connect Figma',
    'Connect Intercom',
    'Connect HubSpot',
    'Connect Airtable',
    'Connect QuickBooks',
    'Connect Xero',
    'Connect Shopify',
    'Connect Mailchimp',
    'Connect Zendesk',
    'Connect Calendly',
    'Connect Asana',
    'Connect Trello',
    'Connect Google Sheets',
    'Connect Google Drive',
    'Connect MySQL',
    'Connect Supabase',
  ]);
  // Exercise directory logos, including apps without a bundled native icon.
  await expect(cards.locator('img')).toHaveCount(21);
  await expect(
    page
      .getByRole('button', { name: 'Connect Notion', exact: true })
      .locator('img')
  ).toHaveCSS('filter', /invert\(0\)/);
  const stripeIcon = page
    .getByRole('button', { name: 'Connect Stripe', exact: true })
    .locator('img');
  await expect
    .poll(() =>
      stripeIcon.evaluate((image: HTMLImageElement) => image.naturalWidth)
    )
    .toBeGreaterThan(0);
  await page.evaluate(async () => {
    await document.fonts.ready;
    await Promise.all(
      Array.from(document.images)
        .filter(
          (image) => image.getBoundingClientRect().top < window.innerHeight
        )
        .map((image) => image.decode())
    );
  });
  await page.screenshot({
    animations: 'disabled',
    path: testInfo.outputPath('onboarding-connectors-fixed.png'),
  });
  await page.getByRole('searchbox').fill('MySQL');
  await expect(
    page.getByRole('button', { name: 'Connect MySQL', exact: true })
  ).toBeVisible();
  await expect(
    page.getByRole('button', { name: 'Connect Slack', exact: true })
  ).toHaveCount(0);
  await page.getByRole('searchbox').fill('Google');
  await expect(
    page.getByRole('button', { name: /Connect Google/ })
  ).toHaveCount(2);
  await expect(
    page.getByRole('button', { name: 'Connect Google Drive', exact: true })
  ).toBeVisible();
  await expect(
    page.getByRole('button', { name: 'Connect Google Sheets', exact: true })
  ).toBeVisible();
  await page.screenshot({
    animations: 'disabled',
    path: testInfo.outputPath('onboarding-google-search.png'),
  });
  await page.getByRole('searchbox').fill('Notion');
  await page.getByRole('button', { name: 'Connect Notion' }).click();
  await expect(
    page.getByRole('button', { name: 'Connected to Notion' })
  ).toBeDisabled();
  await page.reload();
  await expect(
    page.getByRole('button', { name: 'Connected to Linear' })
  ).toBeDisabled();
  await expect(
    page.getByRole('button', { name: 'Connected to Notion' })
  ).toBeDisabled();
});

for (const status of ['notConnected', 'needsReauth'] as const) {
  test(`GitHub uses native account linking from ${status} and returns to tools`, async ({
    page,
  }) => {
    await openFixture(page, '/?view=flow', {
      connectors: [{ slug: 'github', status }],
    });
    await page.evaluate(() =>
      localStorage.setItem(
        'onboarding-flow-step',
        JSON.stringify({ user: 'macro|ada@acme.com', step: 'tools' })
      )
    );
    await page.reload();
    await expect(heading(page, 'Connect your tools.')).toBeVisible();
    await page
      .getByRole('button', { name: 'Connect GitHub', exact: true })
      .click();
    await expect(
      page.getByRole('button', {
        name: 'Connected to GitHub',
        exact: true,
      })
    ).toBeDisabled();
    await expect(heading(page, 'Connect your tools.')).toBeVisible();
    expect((await fakeWorld(page)).connectors).toEqual([
      { slug: 'github', status: 'connected' },
    ]);
    await page.reload();
    await expect(
      page.getByRole('button', {
        name: 'Connected to GitHub',
        exact: true,
      })
    ).toBeDisabled();
  });
}

test('connection status failure holds connecting and offers retry', async ({
  page,
}) => {
  await openFixture(page, '/?view=flow', { connectorsFail: true });
  await page.evaluate(() =>
    localStorage.setItem(
      'onboarding-flow-step',
      JSON.stringify({ user: 'macro|ada@acme.com', step: 'tools' })
    )
  );
  await page.reload();
  for (const name of ['GitHub', 'Notion'])
    await expect(
      page.getByRole('button', { name: `Connect ${name}`, exact: true })
    ).toBeDisabled();
  await expect(
    page.getByRole('button', { name: 'Повторить проверку подключений' })
  ).toBeVisible();
});

test('enables a held tool without reconnecting', async ({ page }) => {
  await openFixture(page, '/?view=flow', {
    connectors: [{ slug: 'linear', status: 'disabled' }],
  });
  await page.evaluate(() =>
    localStorage.setItem(
      'onboarding-flow-step',
      JSON.stringify({ user: 'macro|ada@acme.com', step: 'tools' })
    )
  );
  await page.reload();
  await page
    .getByRole('button', { name: 'Enable Linear', exact: true })
    .click();
  await expect(
    page.getByRole('button', { name: 'Connected to Linear', exact: true })
  ).toBeDisabled();
  expect((await fakeWorld(page)).connectors).toEqual([
    { slug: 'linear', status: 'connected' },
  ]);
});

test('connecting an inbox starts the first suggestions generation once, without routine suggestions', async ({
  page,
}) => {
  await openFixture(page, '/?view=flow&step=tools', {
    suggestionsEnabled: true,
  });
  await expect(heading(page, 'Connect your tools.')).toBeVisible();
  const starts = () =>
    page.evaluate(
      () =>
        window.onboardingFixture
          .calls()
          .filter((call) => call === 'startSuggestionGeneration').length
    );
  expect(await starts()).toBe(0);

  const connect = (addresses: string[]) =>
    page.evaluate((addresses) => {
      const ownerId = window.onboardingFixture.world().viewer?.id ?? '';
      window.onboardingFixture.update({
        emailAccounts: addresses.map((address) => ({
          address,
          isPrimary: true,
          ownerId,
        })),
      });
    }, addresses);
  await connect(['work@example.com']);
  await expect.poll(starts).toBe(1);

  // A second inbox starts nothing more.
  await connect(['work@example.com', 'home@example.com']);
  await page.waitForTimeout(300);
  expect(await starts()).toBe(1);
});

test.describe('a phone browser finishing onboarding', () => {
  test.use({ viewport: { width: 390, height: 664 }, hasTouch: true });

  test('ends on Rox is better on desktop before entering the app', async ({
    page,
  }) => {
    await openFixture(page, '/?view=flow&step=team&handoff', {
      teams: [{ name: 'Acme', ownerId: 'macro|owner@example.com' }],
    });
    await page.getByRole('button', { name: 'Продолжить' }).click();

    await expect(heading(page, 'Rox is better on desktop.')).toBeVisible();
    await expect(
      page.getByRole('link', { name: 'Download mobile app' })
    ).toHaveAttribute('href', /apps\.apple\.com/);
    const continueButton = page.getByRole('button', {
      name: 'Continue in browser',
    });
    await expect(continueButton).toBeInViewport();
    await continueButton.click();

    await expectLanded(page, 'Entered Rox at /home');
    expect(
      (await fakeEvents(page))
        .filter((e) => e.event === 'onboarding_v4_desktop_handoff')
        .map((e) => e.data)
    ).toEqual([{ action: 'viewed' }, { action: 'continue_in_browser' }]);
  });

  test('ends there after the routines step finishes Free', async ({
    page,
  }) => {
    await openFixture(page, '/?view=flow&step=routines&handoff', {
      routineSuggestionsEnabled: true,
      routineSuggestions: { status: 'none', suggestions: [] },
    });
    await expect(
      heading(page, 'Поставьте рутину на автопилот.')
    ).toBeVisible();
    await page
      .getByRole('button', { name: 'Продолжить в рабочее пространство' })
      .click();
    await expect(heading(page, 'Rox is better on desktop.')).toBeVisible();
    await page.getByRole('button', { name: 'Continue in browser' }).click();
    await expectLanded(page, 'Entered Rox at /home');
  });
});

test('an email-code user is advised to connect their verified IMAP email and can still skip', async ({
  page,
}) => {
  await openFixture(page, '/?view=flow&step=work', {
    imapSuggestion: 'alex@example.org',
    outlookAvailable: true,
  });

  await expect(heading(page, 'Connect your work email.')).toBeVisible();
  await expect(
    page.getByRole('button', { name: 'Connect alex@example.org' })
  ).toBeVisible();
  await expect(
    page.getByRole('button', { name: 'Continue with Google' })
  ).toBeVisible();
  await expect(
    page.getByRole('button', { name: 'Continue with Microsoft' })
  ).toBeVisible();
  await expect(
    page.getByRole('button', { name: 'Use a different account' })
  ).toBeVisible();

  await page.getByRole('button', { name: 'Skip for now' }).click();
  await expect(heading(page, 'Connect your tools.')).toBeVisible();
});
