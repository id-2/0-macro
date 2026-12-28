import { readFile } from 'node:fs/promises';
import { expect, type Page, test } from '@playwright/test';

const route = '/tests/functional/rox-identity/index.html';

async function importProject(page: Page, json: string) {
  await page.locator('input[type=file]').setInputFiles({
    name: 'sequence.json',
    mimeType: 'application/json',
    buffer: Buffer.from(json),
  });
}

async function save(page: Page, name: string) {
  const event = page.waitForEvent('download');
  await page.getByRole('button', { name, exact: true }).click();
  return readFile(await (await event).path(), 'utf8');
}

test('switches loops, scrubs the closing transition and reopens an edited project', async ({
  page,
}) => {
  await page.goto(route);
  const menu = page.getByLabel('Sequence', { exact: true });
  for (const name of [
    'Compass',
    'Bubble',
    'Sprint',
    'Ripple',
    'Classic',
    'Play',
  ]) {
    await menu.click();
    await page.getByRole('option', { name: new RegExp('^' + name) }).click();
    await expect(menu).toContainText(name);
  }
  await page.getByText('Edit steps', { exact: false }).click();
  const step = (n: number) =>
    page.getByRole('button', {
      name: new RegExp('^Step ' + n + ' ·'),
    });
  const preview = page.locator('svg[data-rox-state="loading"] path[id]');
  const path = () => preview.getAttribute('d');
  await step(1).click();
  const first = await path();
  expect(first).toBeTruthy();
  await step(10).click();
  expect(await path()).not.toBe(first);
  await page.getByRole('slider', { name: 'Effect' }).press('End');
  await expect.poll(path).toBe(first);
  await page.getByRole('button', { name: 'Move left' }).click();
  await expect(step(9)).toHaveAttribute('aria-pressed', 'true');
  const scrub = page.getByRole('slider', { name: 'Effect' });
  await expect(scrub).toHaveValue('1000');
  await scrub.press('Home');
  const selectedPose = await path();
  const duration = page.getByRole('spinbutton', { name: 'Transition, ms' });
  await duration.fill('235');
  await duration.press('Tab');
  await expect.poll(path).toBe(selectedPose);
  await expect(scrub).toHaveValue('0');
  await page.getByRole('button', { name: /Prism/ }).click();
  const json = await save(page, 'Save JSON');
  const project = JSON.parse(json);
  expect(project.material).toBe('prism');
  expect(project.steps[8]).toMatchObject({ symbol: 1, move: 0.235 });
  await page.reload();
  expect(await save(page, 'Save JSON')).toBe(json);
  await page.getByRole('button', { name: 'Reset motion' }).click();
  await importProject(page, json);
  await expect(
    page.getByRole('button', { name: 'Reset motion' })
  ).toBeVisible();
  expect(await save(page, 'Save JSON')).toBe(json);
  await page.getByLabel('Animate', { exact: true }).click();
  const svg = await save(page, 'Save SVG');
  expect(svg).toContain('calcMode="discrete"');
  expect(svg).toContain('dur="4760ms"');
});

test.describe('touch and reduced motion', () => {
  test.use({
    hasTouch: true,
    viewport: { width: 375, height: 812 },
    reducedMotion: 'reduce',
  });

  test('preserves the last valid sequence at the limits and after bad input', async ({
    page,
  }) => {
    await page.goto(route);
    await page.getByText('Edit steps', { exact: false }).tap();
    const project = (length: number) =>
      JSON.stringify({
        version: 4,
        format: 'rox-one',
        steps: Array(length).fill({ symbol: 9, fx: 71, hold: 0, move: 0.25 }),
      });
    await importProject(page, project(1));
    const buttons = page.getByRole('button', { name: /^Step [0-9]+ ·/ });
    await expect(buttons).toHaveCount(1);
    await expect(page.getByRole('button', { name: 'Remove step' })).toHaveCount(
      0
    );
    await expect(
      page.getByRole('button', { name: 'Play', exact: true })
    ).toHaveCount(0);
    await page.getByRole('button', { name: 'Add step' }).tap();
    await expect(buttons).toHaveCount(2);
    await page.getByRole('button', { name: 'Remove step' }).tap();
    await expect(buttons).toHaveCount(1);
    await importProject(page, project(40));
    await expect(buttons).toHaveCount(40);
    await expect(page.getByRole('button', { name: 'Add step' })).toHaveCount(0);
    await importProject(page, project(41));
    await expect(page.getByText(/Invalid sequence/)).toBeVisible();
    await expect(buttons).toHaveCount(40);
    await importProject(page, '{');
    await expect(page.getByText(/Invalid sequence/)).toBeVisible();
    await expect(buttons).toHaveCount(40);
    expect(
      await page.evaluate(
        () =>
          document.documentElement.scrollWidth <=
          document.documentElement.clientWidth
      )
    ).toBe(true);
  });
});
