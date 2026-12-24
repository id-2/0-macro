import { expect, test } from '@playwright/test';
import type { Agent } from '../../src/lib/service-clients/service-storage/generated/schemas/agent';

function agent(id: string, name: string): Agent {
  return {
    bot: {
      id,
      name,
      handle: name.toLowerCase(),
      kind: 'user',
      has_agent: true,
      created_at: '2026-12-01T00:00:00Z',
      updated_at: '2026-12-01T00:00:00Z',
    },
    channel_ids: [],
    channel_scope: 'all',
    harness: 'claude',
    instructions: '',
    is_coding: false,
    mcp: { type: 'all' },
  };
}

const researcher = '00000000-0000-4000-8000-000000000001';
const analyst = '00000000-0000-4000-8000-000000000002';
const reviewer = '00000000-0000-4000-8000-000000000003';

test.beforeEach(async ({ page }) => {
  // The app defaults to Russian independently of the browser locale.
  await page.addInitScript(() => {
    localStorage.setItem('interface-language-v1', 'en');
  });
  await page.routeWebSocket('**', (socket) => socket.close());
  await page.route('**/__macro_dev/**', (route) => route.abort());
  await page.route('https://**', (route) => route.abort());
  await page.route('**/dss/agents', (route) =>
    route.fulfill({
      json: [
        agent(researcher, 'Researcher'),
        agent(analyst, 'Analyst'),
        agent(reviewer, 'Reviewer'),
      ],
    })
  );
  await page.goto('/tests/functional/assign-agents/index.html');
});

test('assigns several agents to one new comment', async ({ page }) => {
  const editor = page.locator('[contenteditable="true"]');
  const assign = page.getByRole('button', { name: 'Assign agents' });
  const option = (name: string) => page.getByRole('menuitemcheckbox', { name });

  await assign.click();
  await option('Researcher').click();
  await option('Analyst').click();
  await option('Reviewer').click();
  await page.keyboard.press('Escape');

  await expect(editor).toBeFocused();
  await page.keyboard.type('check this claim');
  await expect(editor).toContainText('check this claim');

  // An agent already in the draft cannot be added twice.
  await assign.click();
  await expect(option('Analyst')).toBeChecked();
  await expect(option('Analyst')).toBeDisabled();
  await page.keyboard.press('Escape');

  await editor.press('Enter');
  const posted = page.getByTestId('posted');
  await expect(posted).toContainText('check this claim');
  const comment = JSON.parse((await posted.textContent()) ?? '');
  expect(comment.mentions).toEqual([
    { entity_type: 'bot', entity_id: `bot|${researcher}` },
    { entity_type: 'bot', entity_id: `bot|${analyst}` },
    { entity_type: 'bot', entity_id: `bot|${reviewer}` },
  ]);
});
