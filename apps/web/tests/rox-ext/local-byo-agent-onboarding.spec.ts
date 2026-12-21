import { expect, test } from '@playwright/test';
import { defaultPersonaLoginUrl } from './helpers/rox-ext-harness';

// The browser's local login exchanges a synthetic OTP and session token.
test.use({ trace: 'off' });

test.describe('local BYO-agent onboarding', () => {
  test.skip(
    process.env.LOCAL_E2E !== 'true' ||
      process.env.ROX_AGENT_SETUP_E2E !== 'true',
    'Requires a fresh isolated Stage 1 stack with ENABLE_AGENT_ONBOARDING=true in Cognition'
  );

  test('detects the connected client and recovers from a malformed chat export', async ({
    page,
    context,
  }) => {
    test.skip(
      test.info().project.name !== 'rox-ext-desktop-ru',
      'The single disposable persona must not run in both browser projects'
    );
    const fixture = process.env.ROX_PROXY_ORIGIN;
    if (!fixture) {
      throw new Error('Set ROX_PROXY_ORIGIN to the disposable stack proxy URL');
    }
    const proxy = new URL(fixture);
    expect(
      proxy.origin,
      'Use the explicit HTTPS loopback proxy of the disposable stack'
    ).toMatch(/^https:\/\/(localhost|127\.0\.0\.1):\d+$/);

    // The OTP fixture avoids an inbox; the real UI completes the required
    // WebAuthn ceremony on the stack's configured relying-party origin.
    const login = new URL(defaultPersonaLoginUrl(proxy.origin, 'nel'));
    login.host = proxy.host;
    login.searchParams.set('step', 'verify');
    const origin = login.origin;
    const email = login.searchParams.get('email');
    if (!email) throw new Error('The seed persona has no sign-in email');

    const cdp = await context.newCDPSession(page);
    await cdp.send('WebAuthn.enable');
    await cdp.send('WebAuthn.addVirtualAuthenticator', {
      options: {
        protocol: 'ctap2',
        transport: 'internal',
        hasResidentKey: true,
        hasUserVerification: true,
        isUserVerified: true,
        automaticPresenceSimulation: true,
      },
    });

    const sent = await page.request.post(`${origin}/auth/login/passwordless`, {
      data: { email, redirect_uri: `${proxy.origin}/app` },
      maxRedirects: 0,
    });
    expect(sent.status(), 'start local email-code sign-in').toBe(200);
    const { code } = await sent.json();
    if (typeof code !== 'string' || !/^\d{6}$/.test(code)) {
      throw new Error(
        'Local authentication_service must return the OTP fixture'
      );
    }

    await page.goto(login.href);
    await page.getByLabel(/one-time code/i).fill(code);
    const registered = page.waitForResponse(
      (response) =>
        response.request().method() === 'POST' &&
        new URL(response.url()).pathname === '/auth/login/passwordless/passkey'
    );
    await page.getByRole('button', { name: 'Add passkey' }).click();
    expect((await registered).status(), 'enroll the test passkey').toBe(200);
    const token = (await context.cookies(origin)).find(({ name }) =>
      /(?:macro|rox)-access-token$/.test(name)
    )?.value;
    if (!token) throw new Error('Passkey did not establish a human session');

    await page.goto(`${origin}/app/home`);
    await page
      .getByRole('button', { name: /^(Start setup|Начать настройку)$/ })
      .click();
    const dialog = page.getByRole('dialog', {
      name: /^(Set up Rox with your AI|Настройте Rox с вашим ИИ)$/,
    });
    const waiting = dialog.getByRole('status').filter({
      hasText: /Waiting for authorization|Ожидаем разрешение на подключение/,
    });
    await expect(
      waiting,
      'the fresh seed persona is not yet connected'
    ).toBeVisible();

    const copy = dialog.getByRole('button', {
      name: /^(Copy prompt|Скопировать запрос)$/,
    });
    await expect(copy).toBeHidden();
    const mcp = new URL('/mcp/mcp', proxy);
    await expect(dialog.getByText(mcp.href, { exact: true })).toBeVisible();

    const selected = page.waitForResponse(
      (response) =>
        response.request().method() === 'POST' &&
        new URL(response.url()).pathname === '/cognition/onboarding/agent/start'
    );
    await dialog.getByRole('radio', { name: 'Claude', exact: true }).check();
    expect((await selected).status(), 'save the selected app').toBe(200);

    let reloaded = false;
    page.on('request', (request) => {
      if (
        request.isNavigationRequest() &&
        request.frame() === page.mainFrame()
      ) {
        reloaded = true;
      }
    });
    // A real local MCP call with the same user's session, not third-party OAuth.
    const headers = {
      authorization: `Bearer ${token}`,
      accept: 'application/json, text/event-stream',
      'mcp-protocol-version': '2025-11-25',
    };
    const tools = await page.request.post(mcp.href, {
      headers,
      data: { jsonrpc: '2.0', id: 1, method: 'tools/list', params: {} },
      maxRedirects: 0,
    });
    expect(tools.status(), 'local MCP tool discovery').toBe(200);
    expect(await tools.json()).toMatchObject({
      result: {
        tools: expect.arrayContaining([
          expect.objectContaining({ name: 'rox_onboarding_start' }),
        ]),
      },
    });
    await expect(
      dialog
        .getByRole('status')
        .filter({ hasText: /^(Connected|Подключено): / })
    ).toBeVisible();
    await expect(waiting).toBeHidden();
    await context.grantPermissions(['clipboard-read', 'clipboard-write'], {
      origin,
    });
    await copy.click();
    await expect(
      dialog.getByRole('status').filter({ hasText: /^(Copied|Скопировано)$/ })
    ).toBeVisible();
    const prompt = await page.evaluate(() => navigator.clipboard.readText());
    expect(prompt.trim().split('\n')).toHaveLength(2);
    expect(prompt).toMatch(/Rox onboarding tools|инструментами онбординга Rox/);
    expect(reloaded, 'the dialog advances without reloading the app').toBe(
      false
    );

    const started = await page.request.post(mcp.href, {
      headers,
      data: {
        jsonrpc: '2.0',
        id: 2,
        method: 'tools/call',
        params: {
          name: 'rox_onboarding_start',
          arguments: { client: 'claude', capability: 'cloud' },
        },
      },
      maxRedirects: 0,
    });
    expect(started.status(), 'local MCP onboarding start').toBe(200);
    expect(await started.json()).toMatchObject({
      result: { structuredContent: { run: { state: 'active' } } },
    });

    const input = dialog.getByLabel(/^(Export file|Файл экспорта)$/);
    const upload = dialog.getByRole('button', { name: /^(Upload|Загрузить)$/ });
    const submit = async (buffer: Buffer) => {
      await input.setInputFiles({
        name: 'conversations.json',
        mimeType: 'application/json',
        buffer,
      });
      const queued = page.waitForResponse(
        (response) =>
          response.request().method() === 'POST' &&
          new URL(response.url()).pathname ===
            '/cognition/onboarding/agent/chat-export'
      );
      await upload.click();
      expect((await queued).status(), 'the backend queued the file').toBe(202);
    };

    // The JSON signature passes admission; only the real worker sees that the
    // archive is truncated and records a failure without importing anything.
    await submit(Buffer.from('[{'));
    await expect(
      dialog.getByRole('status').filter({
        hasText: /Could not import the archive|Не удалось импортировать архив/,
      })
    ).toContainText(/Chats added: 0|Добавлено диалогов: 0/, {
      timeout: 30_000,
    });

    await submit(
      Buffer.from(
        JSON.stringify([
          {
            uuid: '00000000-0000-4000-8000-000000000001',
            name: 'Synthetic onboarding conversation',
            created_at: '2024-01-01T00:00:00Z',
            updated_at: '2024-01-01T00:01:00Z',
            chat_messages: [
              {
                sender: 'human',
                created_at: '2024-01-01T00:00:01Z',
                text: 'A synthetic message for the onboarding test.',
              },
            ],
          },
        ])
      )
    );
    await expect(
      dialog.getByRole('status').filter({
        hasText: /Archive processed|Архив обработан/,
      })
    ).toContainText(/Chats added: 1|Добавлено диалогов: 1/, {
      timeout: 30_000,
    });
  });
});
