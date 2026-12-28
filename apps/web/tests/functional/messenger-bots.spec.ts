import { expect, type Page, test } from '@playwright/test';
import type {
  ExternalChatProvider,
  MessengerBotAccount,
  MessengerBotChat,
  MessengerBotDescriptor,
} from '../../src/lib/service-clients/service-storage/generated/schemas';

const USER_ID = 'macro|bot-tester@example.test';

const FIELDS: Partial<
  Record<ExternalChatProvider, MessengerBotDescriptor['fields']>
> = {
  telegram: [{ name: 'token', secret: true }],
  max: [{ name: 'token', secret: true }],
  vk_teams: [
    { name: 'server_url', secret: false },
    { name: 'token', secret: true },
  ],
  bitrix24: [{ name: 'webhook_url', secret: true }],
  lark: [
    { name: 'app_id', secret: false },
    { name: 'app_secret', secret: true },
  ],
};

function descriptor(provider: ExternalChatProvider): MessengerBotDescriptor {
  return {
    provider,
    fields: FIELDS[provider] ?? [],
    listsChats: provider === 'lark',
    reportsEdits: provider !== 'lark',
    reportsDeletions: provider !== 'lark' && provider !== 'telegram',
    capabilities: {
      textLimitBytes: 65_536,
      textLimitChars: 4096,
      captionLimitChars: 1024,
      attachmentLimitBytes: 32 * 1024 * 1024,
      attachmentTypes: ['image/png'],
      maxAttachments: 1,
      mutationWindowSeconds: 600,
    },
  };
}

type Server = {
  on: ExternalChatProvider[];
  accounts: MessengerBotAccount[];
  chats: MessengerBotChat[];
  /** What the next connect answers instead of connecting. */
  refusal?: { status: number; code: string };
  botsStatus: number;
  connects: Record<string, string>[];
  disconnects: unknown[];
};

const chat = (
  remoteId: string,
  name: string,
  over: Partial<MessengerBotChat> = {}
): MessengerBotChat => ({
  remoteId,
  name,
  kind: 'group',
  member: true,
  canPost: true,
  lastActivityAt: '2026-12-21T09:00:00Z',
  ...over,
});

const account = (
  provider: ExternalChatProvider,
  over: Partial<MessengerBotAccount> = {}
): MessengerBotAccount => ({
  id: 'bot-account',
  userId: USER_ID,
  provider,
  server: 'https://api.example.test',
  botId: '42',
  name: 'Release helper',
  username: 'release_helper_bot',
  readsAllMessages: true,
  state: 'connected',
  generation: 3,
  connectedAt: '2026-12-20T09:00:00Z',
  lastSyncedAt: new Date(Date.now() - 120_000).toISOString(),
  ...over,
});

const server = (over: Partial<Server> = {}): Server => ({
  on: ['telegram', 'max', 'vk_teams', 'bitrix24', 'lark'],
  accounts: [],
  chats: [
    chat('-1001', 'Release room'),
    chat('77', 'Ana Ruiz', { kind: 'direct' }),
    chat('-1002', 'Old room', { member: false }),
  ],
  botsStatus: 200,
  connects: [],
  disconnects: [],
  ...over,
});

/** The real client, queries and routes; only the network is mocked. */
async function open(
  page: Page,
  state: Server,
  path = '/external',
  options: { language?: 'en' | 'ru'; theme?: 'light' | 'dark' } = {}
) {
  const origin = test.info().project.use.baseURL;
  await page.addInitScript((language) => {
    localStorage.setItem('macro:login', 'true');
    localStorage.setItem('interface-language-v1', language);
  }, options.language ?? 'en');
  await page.routeWebSocket('**', (socket) => socket.close());
  await page.route('**/*', async (route) => {
    const request = route.request();
    const url = new URL(request.url());
    if (url.origin !== origin) return route.abort();
    if (url.pathname === '/auth/user/legacy_user_permissions')
      return route.fulfill({
        json: {
          userId: USER_ID,
          email: 'bot-tester@example.test',
          permissions: [],
          tutorialComplete: true,
        },
      });
    if (url.pathname === '/dss/messenger-bots')
      return state.botsStatus === 200
        ? route.fulfill({
            json: {
              messengers: state.on.map(descriptor),
              accounts: state.accounts,
            },
          })
        : route.fulfill({ status: state.botsStatus, json: {} });
    const bot = /^\/dss\/messenger-bots\/(\w+)\/(\w+)$/.exec(url.pathname);
    if (bot) {
      const provider = bot[1] as ExternalChatProvider;
      if (bot[2] === 'chats') return route.fulfill({ json: state.chats });
      if (bot[2] === 'disconnect') {
        state.disconnects.push(request.postDataJSON());
        state.accounts = [];
        return route.fulfill({ status: 204 });
      }
      state.connects.push(request.postDataJSON().fields);
      if (state.refusal) {
        const { status, code } = state.refusal;
        state.refusal = undefined;
        return route.fulfill({ status, json: { code, message: code } });
      }
      state.accounts = [account(provider)];
      return route.fulfill({ json: state.accounts[0] });
    }
    if (url.pathname === '/dss/whatsapp/account')
      return route.fulfill({ json: { account: null } });
    if (url.pathname === '/dss/external-chats') {
      if (request.method() === 'GET') return route.fulfill({ json: [] });
      const { remoteId } = request.postDataJSON();
      state.chats = state.chats.map((item) =>
        item.remoteId === remoteId
          ? { ...item, chatId: '0198c000-0000-7000-8000-000000000001' }
          : item
      );
      return route.fulfill({
        json: { id: '0198c000-0000-7000-8000-000000000001' },
      });
    }
    if (/^\/(auth|dss|notification|connection-gateway)\//.test(url.pathname))
      return route.fulfill({ json: {} });
    return route.fallback();
  });
  const query = new URLSearchParams({ path, theme: options.theme ?? 'light' });
  await page.goto(`/tests/functional/messenger-bots/index.html?${query}`);
}

const entry = (page: Page, name: string) =>
  page
    .getByRole('navigation', { name, exact: true })
    .getByRole('button', { name, exact: true });

test('External lists only the messengers that are on, and opens their pages', async ({
  page,
}) => {
  await open(page, server({ on: ['telegram', 'lark'] }));
  await expect(entry(page, 'Telegram')).toBeVisible();
  await expect(entry(page, 'Lark')).toBeVisible();
  await expect(entry(page, 'MAX')).toHaveCount(0);
  await entry(page, 'Telegram').click();
  await expect(page.getByRole('heading', { name: 'Telegram' })).toBeVisible();
  await expect(page.getByLabel('Bot token')).toBeVisible();
});

test('says it could not check the messengers, and checks again', async ({
  page,
}) => {
  const state = server({ botsStatus: 403 });
  await open(page, state, '/external/bot/telegram');
  const main = page.getByRole('main');
  await expect(main.getByText('its state is unknown')).toBeVisible();
  await expect(main.getByText('Not connected')).toHaveCount(0);
  await expect(main.getByLabel('Bot token')).toHaveCount(0);
  await expect(
    page.getByText("Couldn't check the other messengers")
  ).toBeVisible();
  state.botsStatus = 200;
  await main.getByRole('button', { name: 'Try again' }).click();
  await expect(main.getByText('Not connected')).toBeVisible();
});

test('a messenger that is off says so and asks for nothing', async ({
  page,
}) => {
  await open(page, server({ on: [] }), '/external/bot/max');
  await expect(page.getByText('MAX is off')).toBeVisible();
  await expect(page.getByLabel('Bot token')).toHaveCount(0);
});

test('a bot of a messenger that was turned off can still be disconnected', async ({
  page,
}) => {
  const state = server({ on: [], accounts: [account('max')] });
  await open(page, state, '/external/bot/max');
  await expect(page.getByText('is still connected')).toBeVisible();
  await page
    .getByRole('main')
    .getByRole('button', { name: 'Disconnect' })
    .click();
  const dialog = page.getByRole('alertdialog').or(page.getByRole('dialog'));
  await dialog.getByRole('button', { name: 'Disconnect' }).click();
  await expect(page.getByText('is still connected')).toHaveCount(0);
  expect(state.disconnects).toEqual([{ generation: 3 }]);
});

test('explains a bot before connecting it, says why a token failed, then adds one chat', async ({
  page,
}) => {
  const state = server({ refusal: { status: 400, code: 'token_refused' } });
  await open(page, state, '/external/bot/telegram');
  const main = page.getByRole('main');
  for (const fact of ['Access and permissions', 'If you disconnect', 'Limits'])
    await expect(main.getByText(fact, { exact: true })).toBeVisible();
  const connect = main.getByRole('button', { name: 'Connect', exact: true });
  await expect(connect).toBeDisabled();

  const token = main.getByLabel('Bot token');
  await expect(token).toHaveAttribute('type', 'password');
  await token.fill('wrong');
  await token.press('Enter');
  await expect(main.getByRole('alert')).toContainText(
    "Telegram doesn't accept this token"
  );
  await token.fill('42:right');
  await connect.click();

  await expect(main.getByText('Release helper')).toBeVisible();
  expect(state.connects).toEqual([{ token: 'wrong' }, { token: '42:right' }]);
  await expect(main.getByText('no chat is added yet')).toBeVisible();
  // A chat the bot left can't be added.
  await expect(
    main.getByRole('button', { name: 'Add to Rox: Old room' })
  ).toHaveCount(0);
  await main.getByRole('button', { name: 'Add to Rox: Release room' }).click();
  await expect(
    main.getByRole('button', { name: 'Open Release room' })
  ).toBeVisible();
  await expect(
    main.getByRole('button', { name: 'Add to Rox: Ana Ruiz' })
  ).toBeVisible();
});

test('says what a connected bot does not receive and why reading stopped', async ({
  page,
}) => {
  const state = server({
    accounts: [
      account('telegram', {
        readsAllMessages: false,
        lastError: 'bot_in_use',
      }),
    ],
  });
  await open(page, state, '/external/bot/telegram');
  await expect(page.getByText('privacy mode is on')).toBeVisible();
  await expect(
    page.getByText("Another program already receives this bot's messages")
  ).toBeVisible();
});

test('says what disconnecting leaves behind before it disconnects', async ({
  page,
}) => {
  const state = server({ accounts: [account('bitrix24')] });
  await open(page, state, '/external/bot/bitrix24');
  await page.getByRole('button', { name: 'Bitrix24 bot options' }).click();
  await page.getByRole('menuitem', { name: 'Disconnect' }).click();
  const dialog = page.getByRole('alertdialog').or(page.getByRole('dialog'));
  await expect(
    dialog.getByText('The bot and the webhook remain in Bitrix24')
  ).toBeVisible();
  expect(state.disconnects).toEqual([]);
  await dialog.getByRole('button', { name: 'Disconnect' }).click();
  await expect(page.getByLabel('Inbound webhook address')).toBeVisible();
  expect(state.disconnects).toEqual([{ generation: 3 }]);
});

for (const messenger of [
  'telegram',
  'max',
  'vk_teams',
  'bitrix24',
  'lark',
] as const)
  test(`the ${messenger} page fits a phone in Russian`, async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await open(page, server(), `/external/bot/${messenger}`, {
      language: 'ru',
    });
    await expect(
      page.getByRole('button', { name: 'Подключить', exact: true })
    ).toBeVisible();
    const overflow = await page
      .getByRole('main')
      .evaluate((main) => main.scrollWidth - main.clientWidth);
    expect(overflow).toBeLessThanOrEqual(0);
  });
