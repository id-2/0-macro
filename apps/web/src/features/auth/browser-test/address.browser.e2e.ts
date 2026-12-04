import { expect, test } from '@playwright/test';

test('a new user can choose an address on a narrow screen', async ({
  page,
}) => {
  const width = 320;
  const handle = 'w'.repeat(32);
  await page.setViewportSize({ width, height: 844 });
  await page.goto('/address.html');

  const name = page.getByRole('textbox', { name: 'Имя пользователя' });
  const submit = page.getByRole('button', { name: 'Использовать этот адрес' });
  const suffix = page.getByText('@rox.one', { exact: true });
  const submitted = page.getByLabel('Submitted username');
  await expect(name).toBeFocused();
  await expect(name).toHaveValue('');
  await submit.click();
  await expect(submitted).toHaveCount(0);

  await name.fill(handle);
  await expect(name).toHaveValue(handle);
  await expect(suffix).toBeVisible();
  expect(
    await suffix.evaluate(async (element) => {
      await document.fonts.ready;
      const family = getComputedStyle(element)
        .fontFamily.replace(/['"]/g, '')
        .split(',', 1)[0];
      const loaded = Array.from(document.fonts).some(
        (font) =>
          font.family.replace(/['"]/g, '') === 'Inter' &&
          font.status === 'loaded'
      );
      return { family, loaded };
    })
  ).toEqual({ family: 'Inter', loaded: true });

  const [nameBox, suffixBox, formBox] = await Promise.all([
    name.boundingBox(),
    suffix.boundingBox(),
    page.locator('form').filter({ has: name }).boundingBox(),
  ]);
  if (!nameBox || !suffixBox || !formBox) {
    throw new Error(
      'Expected the address form, username, and suffix to have bounds'
    );
  }
  expect(nameBox.x).toBeGreaterThanOrEqual(Math.max(0, formBox.x));
  expect(suffixBox.x).toBeGreaterThanOrEqual(nameBox.x + nameBox.width);
  expect(suffixBox.x + suffixBox.width).toBeLessThanOrEqual(
    Math.min(width, formBox.x + formBox.width)
  );
  expect(suffixBox.y + suffixBox.height / 2).toBeCloseTo(
    nameBox.y + nameBox.height / 2,
    0
  );

  await expect(submitted).toHaveCount(0);
  await submit.click();
  await expect(submitted).toHaveText(handle);
});
