import { expect, type Locator, type Page, test } from '@playwright/test';

const FIXTURE = '/tests/functional/block-whiteboard/index.html';

test.use({ viewport: { width: 1280, height: 800 } });

test.beforeEach(async ({ page }) => {
  // The app defaults to Russian independently of the browser locale.
  await page.addInitScript(() => {
    localStorage.setItem('interface-language-v1', 'en');
  });
  await page.routeWebSocket('**', (socket) => socket.close());
  await page.route('https://**', (route) => route.abort());
  await page.goto(FIXTURE);
  await expect(page.getByRole('region', { name: 'Whiteboard' })).toBeVisible();
});

async function box(locator: Locator) {
  const found = await locator.boundingBox();
  if (!found) throw new Error('Not on the page');
  return found;
}

async function drag(page: Page, handle: Locator, dx: number, dy: number) {
  const { x, y, width, height } = await box(handle);
  await page.mouse.move(x + width / 2, y + height / 2);
  await page.mouse.down();
  await page.mouse.move(x + width / 2 + dx, y + height / 2 + dy, { steps: 4 });
  await page.mouse.up();
}

const card = (page: Page, id: string) =>
  page.locator('[data-board-card]').filter({ hasText: id });
const section = (page: Page) =>
  page
    .locator('[data-board-element]')
    .filter({ has: page.getByRole('textbox', { name: 'Section title' }) });

test('keeps a section, arrow, image and nested board after a reload', async ({
  page,
}) => {
  await page.getByRole('button', { name: 'Add a section' }).click();
  const title = page.getByRole('textbox', { name: 'Section title' });
  await title.fill('Ideas');
  await title.press('Enter');
  await page.getByRole('button', { name: 'Section color' }).click();
  await page.getByRole('menuitemradio', { name: 'Green' }).click();

  const draw = page.getByRole('button', { name: 'Draw an arrow' });
  await draw.click();
  await expect(page.locator('[data-board-target]')).toHaveCount(4);
  await draw.press('Escape');
  await expect(page.locator('[data-board-target]')).toHaveCount(0);
  await draw.click();
  await page.getByRole('button', { name: 'Connect: Alpha' }).click();
  await page.getByRole('button', { name: 'Connect: Gamma' }).click();
  await page.getByRole('button', { name: 'Add a caption' }).click();
  const caption = page.getByRole('textbox', { name: 'Caption' });
  await expect(caption).toBeFocused();
  await caption.fill('leads to');
  await caption.press('Enter');

  await page.getByRole('button', { name: 'Add an image' }).click();
  await page.getByRole('button', { name: 'Roadmap canvas' }).click();
  await expect(page.getByRole('img', { name: 'Roadmap canvas' })).toBeVisible();

  await page
    .getByRole('button', { name: 'Add a nested board or document' })
    .click();
  await page.getByRole('button', { name: 'Roadmap canvas' }).click();
  await expect(page.locator('[data-board-element]')).toHaveCount(3);

  await page.reload();
  await expect(page.locator('[data-board-element]')).toHaveCount(3);
  await expect(title).toHaveValue('Ideas');
  await expect(page.locator('[data-board-arrow]')).toHaveText('leads to');
  await expect(page.getByRole('img', { name: 'Roadmap canvas' })).toBeVisible();
  await page.getByRole('button', { name: 'Open', exact: true }).click();
  await expect(page.getByTestId('opened')).toHaveText('nested-1');
});

test('drags a section with the cards inside it, and only those', async ({
  page,
}) => {
  await page.getByRole('button', { name: 'Add a section' }).click();
  await drag(
    page,
    section(page).getByRole('button', {
      name: 'Drag or use arrow keys to move',
    }),
    0,
    200
  );
  const area = await box(section(page));
  const alpha = await box(card(page, 'Alpha'));
  const inside = (item: typeof area) => {
    const x = item.x + item.width / 2;
    const y = item.y + item.height / 2;
    return (
      x > area.x &&
      x < area.x + area.width &&
      y > area.y &&
      y < area.y + area.height
    );
  };
  // Put Alpha in the section and leave the rest where they are.
  await drag(
    page,
    card(page, 'Alpha').getByRole('button', {
      name: 'Drag or use arrow keys to move this card',
    }),
    area.x + 40 - alpha.x,
    area.y + 120 - alpha.y
  );
  const before = {
    alpha: await box(card(page, 'Alpha')),
    beta: await box(card(page, 'Beta')),
  };
  expect(inside(before.alpha)).toBe(true);
  const betaInside = inside(before.beta);
  await section(page)
    .getByRole('button', { name: 'Drag or use arrow keys to move' })
    .first()
    .press('ArrowRight');
  await expect
    .poll(async () => (await box(card(page, 'Alpha'))).x - before.alpha.x)
    .toBe(8);
  expect((await box(card(page, 'Beta'))).x - before.beta.x).toBe(
    betaInside ? 8 : 0
  );
});

test('keeps zoom and scroll when a card property is saved', async ({
  page,
}) => {
  for (let step = 0; step < 4; step++)
    await page.getByRole('button', { name: 'Zoom in' }).click();
  const board = page.getByRole('region', { name: 'Whiteboard' });
  await board.evaluate((element) => element.scrollTo(150, 60));
  const scroll = () =>
    board.evaluate((element) => [element.scrollLeft, element.scrollTop]);
  expect(await scroll()).toEqual([150, 60]);
  await card(page, 'Beta')
    .getByRole('button', { name: 'Edit tags and properties' })
    .click();
  await expect(card(page, 'Beta')).toContainText('Reviewed');
  expect(await scroll()).toEqual([150, 60]);
  await expect(page.getByText('200%')).toBeVisible();
});

test('a reader sees the board without controls that change it', async ({
  page,
}) => {
  await page.getByRole('button', { name: 'Add a section' }).click();
  await page.goto(`${FIXTURE}?reader`);
  await expect(page.locator('[data-board-element]')).toHaveCount(1);
  await expect(page.getByRole('button', { name: 'Add a section' })).toHaveCount(
    0
  );
  await expect(
    page.getByRole('button', { name: 'Remove from the board' })
  ).toHaveCount(0);
});

test('keeps a title being typed when someone else edits the document', async ({
  page,
}) => {
  await page.getByRole('button', { name: 'Add a section' }).click();
  const title = page.getByRole('textbox', { name: 'Section title' });
  await title.pressSequentially('Half a ti');
  await page.evaluate(() => {
    window.dispatchEvent(new Event('fixture:remote-edit'));
  });
  await expect(title).toHaveValue('Half a ti');
  await title.pressSequentially('tle');
  await title.press('Enter');
  await expect(title).toHaveValue('Half a title');
  await page.reload();
  await expect(title).toHaveValue('Half a title');
});

test('resizes a section past a larger one', async ({ page }) => {
  const add = page.getByRole('button', { name: 'Add a section' });
  const resize = page.getByRole('button', {
    name: 'Drag or use arrow keys to resize',
  });
  await add.click();
  const first = page.locator('[data-board-element]').first();
  const id = await first.getAttribute('data-board-element');
  // Make room, so both handles can be reached.
  await drag(page, resize.first(), -300, -200);
  await add.click();
  const small = page.locator(`[data-board-element="${id}"]`);
  const handle = small.getByRole('button', {
    name: 'Drag or use arrow keys to resize',
  });
  const other = page.locator(
    `[data-board-element]:not([data-board-element="${id}"])`
  );
  await drag(
    page,
    other.getByRole('button', { name: 'Drag or use arrow keys to move' }),
    320,
    0
  );
  const before = await box(small);
  await drag(page, handle, 420, 260);
  const after = await box(small);
  expect(after.width - before.width).toBeCloseTo(420, 0);
  expect(after.height - before.height).toBeCloseTo(260, 0);

  await other
    .getByRole('button', { name: 'Drag or use arrow keys to resize' })
    .focus();
  const larger = other.getByRole('button', {
    name: 'Drag or use arrow keys to resize',
  });
  for (let step = 0; step < 6; step++) await larger.press('Shift+ArrowDown');
  await expect(larger).toBeFocused();
});

test('draws an arrow with the keyboard alone', async ({ page }) => {
  await page.getByRole('button', { name: 'Draw an arrow' }).press('Enter');
  const alpha = page.getByRole('button', { name: 'Connect: Alpha' });
  await alpha.press('Enter');
  await expect(alpha).toBeFocused();
  await expect(alpha).toHaveAttribute('aria-pressed', 'true');
  await page.getByRole('button', { name: 'Connect: Beta' }).press('Enter');
  await expect(page.locator('[data-board-arrow]')).toHaveCount(1);
});

test('connects an element inside a section, not the section over it', async ({
  page,
}) => {
  // The section comes last, so only stacking keeps the board reachable.
  await page
    .getByRole('button', { name: 'Add a nested board or document' })
    .click();
  await page.getByRole('button', { name: 'Roadmap canvas' }).click();
  await page.getByRole('button', { name: 'Add a section' }).click();
  const nested = page
    .locator('[data-board-element]')
    .filter({ hasText: 'Roadmap canvas' });
  const id = await nested.getAttribute('data-board-element');
  await page.getByRole('button', { name: 'Draw an arrow' }).click();
  const target = page.locator(`[data-board-target="element:${id}"]`);
  const { x, y, width, height } = await box(target);
  const hit = await page.evaluate(
    ([left, top]) =>
      document.elementFromPoint(left, top)?.getAttribute('data-board-target'),
    [x + width - 6, y + height - 6]
  );
  expect(hit).toBe(`element:${id}`);
});
