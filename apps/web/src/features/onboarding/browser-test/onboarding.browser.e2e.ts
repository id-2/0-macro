import { expect, test } from '@playwright/test';
import { fixtureConnectorIcon } from '../tests/connector-icons';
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
  expect(world.teams).toEqual([{ name: 'Acme' }]);
  expect(world.connectedTools).toEqual(['linear']);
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

test('an existing team member just confirms and moves on', async ({ page }) => {
  await openFixture(page, '/?view=flow', { teams: [{ name: 'Acme' }] });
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
      ['slack_v2', 'Slack'],
      ['linear', 'Linear'],
    ].map(([slug, name]) => ({
      slug,
      name,
      iconUrl: fixtureConnectorIcon(slug),
    })),
    nativeTools: [
      {
        url: 'https://mcp.linear.app/mcp/',
        server_name: 'My issues',
        authenticated: true,
        enabled: true,
      },
    ],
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

for (const githubLinkStatus of [
  'unlinked',
  'reauthentication_required',
] as const) {
  test(`GitHub uses native account linking from ${githubLinkStatus} and returns to tools`, async ({
    page,
  }) => {
    await openFixture(page, '/?view=flow', {
      githubLinkStatus,
      connectedTools: ['github'],
      nativeTools: [
        {
          url: 'https://api.githubcopilot.com/mcp',
          authenticated: true,
          enabled: true,
          server_name: 'GitHub MCP',
        },
      ],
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
        name: 'Account linked to GitHub',
        exact: true,
      })
    ).toBeDisabled();
    await expect(heading(page, 'Connect your tools.')).toBeVisible();
    expect((await fakeWorld(page)).githubLinkStatus).toBe('linked');
    await page.reload();
    await expect(
      page.getByRole('button', {
        name: 'Account linked to GitHub',
        exact: true,
      })
    ).toBeDisabled();
  });
}

test('connection status failure leaves native GitHub available', async ({
  page,
}) => {
  await openFixture(page, '/?view=flow', { connectionFailures: ['pipedream'] });
  await page.evaluate(() =>
    localStorage.setItem(
      'onboarding-flow-step',
      JSON.stringify({ user: 'macro|ada@acme.com', step: 'tools' })
    )
  );
  await page.reload();
  await expect(
    page.getByRole('button', { name: 'Connect GitHub', exact: true })
  ).toBeEnabled();
  await expect(
    page.getByRole('button', { name: 'Connect Notion', exact: true })
  ).toBeDisabled();
  await expect(
    page.getByRole('button', { name: 'Повторить проверку подключений' })
  ).toBeVisible();
});

test('enables an existing native tool without reconnecting', async ({
  page,
}) => {
  await openFixture(page, '/?view=flow', {
    nativeTools: [
      {
        url: 'https://mcp.linear.app/mcp',
        server_name: 'Linear',
        authenticated: true,
        enabled: false,
      },
    ],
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
  expect((await fakeWorld(page)).connectedTools).toEqual([]);
  expect((await fakeWorld(page)).nativeTools[0].enabled).toBe(true);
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
