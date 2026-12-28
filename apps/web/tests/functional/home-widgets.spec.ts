import { expect, type Page, test } from '@playwright/test';
import {
  message,
  type StubLetter,
  type StubServer,
  type StubSession,
  type StubState,
  stubServer,
} from './home-widgets/stub-server';

const FIXTURE = '/tests/functional/home-widgets/index.html';

const CONTRACT: StubLetter = {
  id: '01a2f000-0000-7000-8000-000000000011',
  subject: 'Договор на подпись',
  sender: 'Отправитель один',
  minutes: 12,
  needsReply: true,
  dueOn: '2020-01-31',
};
const NEWS: StubLetter = {
  id: '01a2f000-0000-7000-8000-000000000012',
  subject: 'Новости недели',
  sender: 'Рассылка',
  minutes: 90,
};

const STEPS = `Собрал сводку по трём отчётам.

## Следующие шаги
1. Сверить цифры
2. Подготовить таблицу`;

const REPORT: StubSession = {
  id: '01a2f000-0000-7000-8000-000000000021',
  name: 'Сводка по отчётам',
  minutes: 5,
  messages: [
    message(0, 'user', 'Собери сводку'),
    message(0, 'agent', STEPS, { stop: { kind: 'end_turn' } }),
  ],
};
const QUESTION: StubSession = {
  id: '01a2f000-0000-7000-8000-000000000022',
  name: 'Очистка черновиков',
  minutes: 9,
  turnState: 'blocked',
  messages: [
    message(0, 'user', 'Разбери черновики'),
    message(0, 'agent', 'Нужно разрешение на запись.', {
      parts: [
        {
          kind: 'tool_approval',
          approvalId: 'approval',
          serverSlug: 'mail',
          serverName: 'Почта',
          toolName: 'UpdateDraft',
          arguments: {},
          requestedBy: null,
          status: 'pending',
        },
      ],
    }),
  ],
};

const state = (changes: Partial<StubState> = {}): StubState => ({
  inboxes: 'connected',
  letters: [CONTRACT, NEWS],
  sessions: [REPORT, QUESTION],
  settings: {
    mail: {
      incoming: true,
      needsReply: true,
      brief: true,
      drafts: true,
      rows: 5,
    },
    sessions: { waiting: true, finished: true, nextSteps: true, rows: 5 },
    tracking: { actions: false, workspace: false },
  },
  draft: { outcome: 'created', draft_id: 'draft' },
  ...changes,
});

async function openHome(
  page: Page,
  changes: Partial<StubState> = {},
  flags?: Record<string, boolean>
): Promise<StubServer> {
  const server = await stubServer(page, state(changes), flags);
  await page.goto(FIXTURE);
  await expect(page.getByTestId('home-bento-view')).toBeVisible();
  return server;
}

const mail = (page: Page) => page.getByTestId('bento-slot-mail-assistant');
const sessions = (page: Page) => page.getByTestId('bento-slot-session-review');
const session = (page: Page, { name }: StubSession) =>
  sessions(page).getByRole('listitem').filter({ hasText: name });
const section = (page: Page, name: string) =>
  mail(page).getByRole('region', { name });

test.beforeEach(({ page }) =>
  page.setViewportSize({ width: 1280, height: 1000 })
);

test('mail shows the brief, who waits for a reply and the inbox', async ({
  page,
}) => {
  const server = await openHome(page);

  await expect(section(page, 'Бриф')).toContainText(
    '1 письмо ждёт вашего ответа'
  );
  await expect(section(page, 'Ждут вашего ответа')).toContainText(
    CONTRACT.subject
  );
  await expect(section(page, 'Ждут вашего ответа')).not.toContainText(
    NEWS.subject
  );
  await expect(section(page, 'Последние входящие')).toContainText(NEWS.subject);
  await expect(section(page, 'Последние входящие')).toContainText(
    CONTRACT.subject
  );
  expect(server.errors).toEqual([]);
});

test('the draft button saves one draft and sends nothing', async ({ page }) => {
  const server = await openHome(page);
  const prepare = page.getByRole('button', {
    name: `Подготовить черновик ответа: ${CONTRACT.subject}`,
  });
  // The letter is in two lists and has one button.
  await expect(prepare).toHaveCount(1);
  await prepare.click();

  await expect(mail(page)).toContainText(
    'Черновик готов. Письмо не отправлено.'
  );
  await expect(prepare).toHaveCount(0);
  await expect(
    mail(page).getByRole('button', { name: 'Открыть черновик' })
  ).toBeVisible();
  expect(server.drafts).toEqual([CONTRACT.id]);
  expect(server.sent).toEqual([]);
});

test('a draft that failed says so and can be tried again', async ({ page }) => {
  const server = await openHome(page, { draft: 'fail' });
  const prepare = page.getByRole('button', {
    name: `Подготовить черновик ответа: ${CONTRACT.subject}`,
  });
  await prepare.click();
  await expect(mail(page)).toContainText('Черновик не создан.');

  server.state.draft = { outcome: 'created', draft_id: 'draft' };
  await prepare.click();
  await expect(mail(page)).toContainText('Черновик готов.');
  expect(server.drafts).toEqual([CONTRACT.id, CONTRACT.id]);
});

test('OK sends exactly the steps on screen, once', async ({ page }) => {
  const server = await openHome(page);
  const report = session(page, REPORT);
  await expect(report).toContainText('Собрал сводку по трём отчётам.');
  await expect(report.getByRole('list').getByRole('listitem')).toHaveText([
    'Сверить цифры',
    'Подготовить таблицу',
  ]);
  expect(server.prompts).toEqual([]);

  await report.getByRole('button', { name: /^ОК/ }).dblclick();
  await expect(report).toContainText('Отправлено.');
  expect(server.prompts).toHaveLength(1);
  expect(server.prompts[0]).toMatchObject({
    sessionId: REPORT.id,
    request: {
      type: 'prompt',
      prompt:
        'Согласен. Продолжай по этим следующим шагам:\n\n1. Сверить цифры\n2. Подготовить таблицу',
    },
  });
});

test('Change sends nothing without a comment, then the comment and the steps', async ({
  page,
}) => {
  const server = await openHome(page);
  const report = session(page, REPORT);
  await report.getByRole('button', { name: /^Изменить/ }).click();

  const comment = report.getByRole('textbox', {
    name: 'Что изменить или сделать',
  });
  const send = report.getByRole('button', { name: 'Отправить агенту' });
  await expect(comment).toBeFocused();
  await expect(send).toBeDisabled();
  await comment.fill('Сначала покажи таблицу');
  await send.click();

  await expect(report).toContainText('Отправлено.');
  expect(server.prompts).toHaveLength(1);
  const { request } = server.prompts[0]!;
  expect(request).toMatchObject({ type: 'prompt' });
  const prompt = 'prompt' in request ? request.prompt : '';
  expect(prompt).toContain('Сначала покажи таблицу');
  expect(prompt).toContain('1. Сверить цифры\n2. Подготовить таблицу');
});

test('an answer to a result that has changed is not sent', async ({ page }) => {
  const server = await openHome(page);
  const report = session(page, REPORT);
  const approve = report.getByRole('button', { name: /^ОК/ });
  await expect(approve).toBeVisible();

  // Someone answered in the session after this page read it.
  server.state.sessions = [
    {
      ...REPORT,
      messages: [
        ...REPORT.messages,
        message(1, 'user', 'Остановись'),
        message(1, 'agent', 'Остановился.', { stop: { kind: 'end_turn' } }),
      ],
    },
    QUESTION,
  ];
  await approve.click();

  await expect(report).toContainText('Остановился.');
  await expect(report).toContainText(
    'Не отправлено: сессия с тех пор изменилась.'
  );
  expect(server.prompts).toEqual([]);
});

test('a session asking for permission is answered in the session', async ({
  page,
}) => {
  const server = await openHome(page);
  const question = session(page, QUESTION);
  await expect(question).toContainText('Агент просит разрешение или ответ.');
  await expect(question.getByRole('button', { name: /^ОК/ })).toHaveCount(0);

  await question.getByRole('button', { name: 'Открыть сессию' }).click();
  await expect(page.getByTestId('opened')).toHaveText(`agent:${QUESTION.id}`);
  expect(server.prompts).toEqual([]);
});

test('a session is not shown or answered beyond the rights to it', async ({
  page,
}) => {
  await openHome(page, {
    sessions: [
      { ...REPORT, canEdit: false },
      { ...QUESTION, refused: true },
    ],
  });
  const readOnly = session(page, REPORT);
  await expect(readOnly).toContainText(
    'Вы можете читать эту сессию, но не отвечать в ней.'
  );
  await expect(readOnly.getByRole('button', { name: /^ОК/ })).toHaveCount(0);
  await expect(session(page, QUESTION)).toContainText(
    'У вас нет доступа к этой сессии.'
  );
});

test('settings are saved and hold after a reload', async ({ page }) => {
  const server = await openHome(page);
  await expect(section(page, 'Бриф')).toBeVisible();
  await mail(page).getByRole('button', { name: 'Настройки: Почта' }).click();
  await page.getByRole('switch', { name: 'Бриф' }).press('Space');
  await page.getByRole('button', { name: 'Меньше строк' }).click();

  await expect(section(page, 'Бриф')).toHaveCount(0);
  await expect
    .poll(() => server.patches)
    .toEqual([{ mail: { brief: false } }, { mail: { rows: 4 } }]);

  await page.reload();
  await expect(section(page, 'Последние входящие')).toBeVisible();
  await expect(section(page, 'Бриф')).toHaveCount(0);
});

test('Home reports places and states, and use only once it is allowed', async ({
  page,
}) => {
  const server = await openHome(page);
  await expect.poll(() => server.reports.length).toBeGreaterThan(0);
  expect(server.reports.at(-1)).toEqual({
    surface: 'browser',
    actions: [],
    widgets: [
      { id: 'mail-assistant', state: 'ready' },
      { id: 'session-review', state: 'ready' },
    ],
  });

  await mail(page).getByRole('button', { name: 'Настройки: Почта' }).click();
  await page
    .getByRole('switch', { name: 'Как часто я нажимаю кнопки' })
    .press('Space');
  await page.keyboard.press('Escape');
  await section(page, 'Последние входящие')
    .getByRole('button', { name: NEWS.subject })
    .first()
    .click();
  await expect
    .poll(() => server.reports.flatMap(({ actions }) => actions ?? []))
    .toContainEqual({
      widget: 'mail-assistant',
      action: 'open_item',
      count: 1,
    });
});

test('Home reports nothing about widgets while another page is open', async ({
  page,
}) => {
  const server = await stubServer(page, state());
  await page.clock.install();
  await page.goto(`${FIXTURE}?brief`);
  await expect(page.getByText('Brief')).toBeVisible();
  await page.clock.runFor(10_000);
  expect(server.reports).toEqual([]);

  await page.getByRole('button', { name: 'Widgets' }).click();
  await expect(session(page, REPORT)).toBeVisible();
  await page.clock.runFor(10_000);
  await expect
    .poll(() => server.reports.at(-1)?.widgets)
    .toEqual([
      { id: 'mail-assistant', state: 'ready' },
      { id: 'session-review', state: 'ready' },
    ]);
});

for (const [inboxes, text] of [
  ['none', 'Почтовый ящик не подключён.'],
  ['expired', 'Почтовый ящик нужно подключить заново.'],
  ['refused', 'У вас нет доступа к почте в этом аккаунте.'],
  ['broken', 'Не удалось загрузить'],
] as const) {
  test(`mail with inboxes ${inboxes} says why nothing is shown`, async ({
    page,
  }) => {
    await openHome(page, { inboxes });
    await expect(mail(page)).toContainText(text);
    await expect(mail(page)).not.toContainText(CONTRACT.subject);
  });
}

test('empty lists and mail without Focus say so', async ({ page }) => {
  await openHome(
    page,
    { letters: [], sessions: [] },
    { 'enable-email-focus': false }
  );
  await expect(mail(page)).toContainText('Во входящих пусто.');
  await expect(mail(page)).toContainText('Разбор почты в этом аккаунте');
  await expect(sessions(page)).toContainText('Итогов, которые ждут вас, нет.');
});

test('nothing scrolls sideways on a phone', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await openHome(page);
  await expect(session(page, REPORT)).toBeVisible();
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - window.innerWidth
  );
  expect(overflow).toBeLessThanOrEqual(0);
});
