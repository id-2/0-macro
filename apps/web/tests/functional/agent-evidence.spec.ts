import { expect, test } from '@playwright/test';

const GROUPS = [
  'Source',
  'Instructions',
  'Run by',
  'Access',
  'Actions',
  'Changes',
  'Checks',
  'Review',
  'Record',
];

test.beforeEach(async ({ page }) => {
  // The app defaults to Russian independently of the browser locale.
  await page.addInitScript(() =>
    localStorage.setItem('interface-language-v1', 'en')
  );
  await page.goto('/tests/functional/agent-evidence/index.html');
});

test('green checks do not pass a result that changed its own rules', async ({
  page,
}) => {
  const card = page.getByRole('region', { name: 'Rules changed' });
  await expect(card.getByRole('status')).toContainText(
    'Needs a person to review it'
  );
  await expect(card.getByRole('listitem')).toHaveText([
    'CLAUDE.md',
    '.github/workflows/checks.yml',
  ]);
  await expect(card.getByText('2 passed, 0 failed, 0 running')).toBeVisible();

  await card.getByRole('button', { name: 'Approve' }).click();
  await expect(card.getByText('Approved by Reviewer')).toBeVisible();
  // An approval does not hide what was changed.
  await expect(card.getByRole('listitem')).toHaveCount(2);
});

test('every group is named even when nothing was recorded', async ({
  page,
}) => {
  const card = page.getByRole('region', { name: 'Nothing recorded' });
  for (const group of GROUPS)
    await expect(card.getByText(group, { exact: true })).toBeVisible();
  await expect(card.getByText('Not recorded', { exact: true })).toHaveCount(9);
  await expect(card.getByRole('button')).toHaveCount(0);
});
