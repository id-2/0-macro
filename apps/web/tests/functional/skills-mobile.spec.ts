import { expect, type Locator, type Page, test } from '@playwright/test';
import type { RegisteredSkillDetail } from '../../src/lib/service-clients/service-storage/skills';

const NOW = '2026-12-20T09:00:00Z';

function skill(id: string, title: string): RegisteredSkillDetail {
  const revision = {
    id: `${id}-r1`,
    skillId: id,
    revisionNumber: 1,
    contentSha256: 'a'.repeat(64),
    markdownBody: 'Collect the results.',
    frontmatterJson: {},
    createdBy: 'system',
    createdAt: NOW,
  };
  return {
    id,
    slug: id,
    scopeKind: 'personal',
    title,
    description: 'Collects the results of the week.',
    tags: [],
    latestRevisionId: revision.id,
    latestRevisionNumber: 1,
    latestContentSha256: revision.contentSha256,
    enabled: true,
    activeBindingsCount: 0,
    createdAt: NOW,
    updatedAt: NOW,
    latestMarkdownBody: revision.markdownBody,
    latestFrontmatterJson: {},
    revisions: [revision],
    bindings: [],
  };
}

const SKILLS = [
  skill('weekly-report', 'Weekly report'),
  skill('release-notes', 'Release notes'),
];

async function mount(page: Page, query = '') {
  const origin = test.info().project.use.baseURL;
  await page.addInitScript(() => {
    localStorage.setItem('macro:login', 'true');
    localStorage.setItem('interface-language-v1', 'en');
  });
  await page.routeWebSocket('**', (socket) => socket.close());
  await page.route('**/*', async (route) => {
    const url = new URL(route.request().url());
    if (url.origin !== origin) return route.abort();
    if (url.pathname === '/auth/user/legacy_user_permissions')
      return route.fulfill({
        json: {
          userId: 'macro|skills-tester@example.test',
          email: 'skills-tester@example.test',
          permissions: [],
          tutorialComplete: true,
        },
      });
    if (url.pathname.endsWith('/skills'))
      return route.fulfill({ json: { items: SKILLS } });
    const open = SKILLS.find(({ id }) =>
      url.pathname.endsWith(`/skills/${id}`)
    );
    if (open) return route.fulfill({ json: open });
    if (/^\/(auth|dss|notification|connection-gateway)\//.test(url.pathname))
      return route.fulfill({ status: 404, json: {} });
    return route.fallback();
  });
  await page.goto(
    `${origin}/tests/functional/skills-mobile/index.html${query}`
  );
}

const bottom = async (locator: Locator) => {
  const box = await locator.boundingBox();
  if (!box) throw new Error('not on screen');
  return box.y + box.height;
};

test.describe('Skills on a phone', () => {
  test.use({
    viewport: { width: 390, height: 844 },
    isMobile: true,
    hasTouch: true,
  });

  test('keeps the list below the floating header, which holds New', async ({
    page,
  }) => {
    await mount(page);
    const create = page.getByRole('button', { name: 'New skill' });
    await expect(create).toHaveCount(1);
    const search = page.getByTestId('skills-search-input');
    const top = (await search.boundingBox())?.y ?? 0;
    expect(top).toBeGreaterThan(await bottom(create));

    // The shell's strip covers whatever the view draws there itself.
    await expect(
      page.getByTestId('skills-view').getByRole('button', { name: 'New skill' })
    ).toHaveCount(0);

    await create.tap();
    await expect(page.getByRole('dialog')).toBeVisible();
  });

  for (const query of ['', '?history'])
    test(`has one Back, which returns from a skill to the list first${query}`, async ({
      page,
    }) => {
      await mount(page, query);
      await page.getByRole('button', { name: /Release notes/ }).tap();
      const name = page.getByRole('heading', { name: 'Release notes' });
      await expect(name).toBeVisible();
      const back = page.getByRole('button', { name: /back/i });
      await expect(back).toHaveCount(1);
      expect((await name.boundingBox())?.y).toBeGreaterThan(await bottom(back));
      await expect(
        page.getByTestId('skills-view').getByRole('button', { name: /back/i })
      ).toHaveCount(0);

      await back.tap();
      await expect(page.getByTestId('skills-catalog-list')).toBeVisible();
      await expect(name).toBeHidden();
      const left = page.locator('html[data-left]');
      await expect(left).toHaveCount(0);

      // From the list, Back leaves Skills, and shows only with history.
      if (query) {
        await back.tap();
        await expect(left).toHaveCount(1);
      } else await expect(back).toHaveCount(0);
    });
});
