import { createHash } from 'node:crypto';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { createHandler, handlerFor } from './app';
import { parseConfig } from './config';

const { listDeploySecrets, readWranglerConfig } = vi.hoisted(() => ({
  listDeploySecrets: vi.fn(),
  readWranglerConfig: vi.fn(),
}));
vi.mock('node:child_process', () => ({ execFileSync: listDeploySecrets }));
vi.mock('wrangler', () => ({ unstable_readConfig: readWranglerConfig }));

const BINDINGS = {
  ENVIRONMENT: 'test',
  ROX_ENV: 'dev',
  RESOURCE_URL: 'https://mcp-chatgpt.test/mcp',
  AUTHORIZATION_SERVER_URL: 'https://auth.test',
  TOOL_GROUPING: 'entity',
  ROX_HOSTS: JSON.stringify({
    storage: 'https://storage.test',
    auth: 'https://auth-service.test',
  }),
  PERSON_TOKEN_KEY: btoa('k'.repeat(32)),
};

function rpc(method: string, params: object, token?: string) {
  return new Request('https://mcp-chatgpt.test/mcp', {
    method: 'POST',
    headers: {
      'content-type': 'application/json',
      accept: 'application/json, text/event-stream',
      ...(token ? { authorization: `Bearer ${token}` } : {}),
    },
    body: JSON.stringify({ jsonrpc: '2.0', id: 1, method, params }),
  });
}

function stubRoxFetch(
  appFetch: (input: Request | string, init?: RequestInit) => Response | Promise<Response> = () => new Response(null, { status: 404 })
) {
  vi.stubGlobal('fetch', async (input: Request | string, init?: RequestInit) => {
    const url = new URL(typeof input === 'string' ? input : input.url);
    if (url.hostname !== 'auth.test' || url.pathname !== '/chatgpt-mcp')
      return appFetch(input, init);
    const request = new Request(input, init);
    const { method } = await request.json() as { method: string };
    const result = method === 'tools/list'
      ? { tools: [] }
      : { messages: [{ role: 'user', content: { type: 'text', text: 'Call rox_onboarding_start and follow its next step.' } }] };
    return Response.json({ jsonrpc: '2.0', id: 1, result });
  });
}

beforeEach(() => stubRoxFetch());

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('createHandler', () => {
  test('protected-resource metadata names this resource and the broker', async () => {
    const handle = createHandler(parseConfig(BINDINGS));

    const response = await handle(
      new Request(
        'https://mcp-chatgpt.test/.well-known/oauth-protected-resource/mcp'
      )
    );

    expect(await response.json()).toEqual({
      resource: 'https://mcp-chatgpt.test/mcp',
      authorization_servers: ['https://auth.test'],
      bearer_methods_supported: ['header'],
      resource_name: 'Macro',
    });
  });

  test('the OpenAI apps challenge serves the configured token', async () => {
    const handle = createHandler(
      parseConfig({ ...BINDINGS, OPENAI_APPS_CHALLENGE: 'challenge-token' })
    );

    const response = await handle(
      new Request('https://mcp-chatgpt.test/.well-known/openai-apps-challenge')
    );

    expect(response.status).toBe(200);
    expect(await response.text()).toBe('challenge-token');
  });

  test('the OpenAI apps challenge is a 404 without a token', async () => {
    const handle = createHandler(parseConfig(BINDINGS));

    const response = await handle(
      new Request('https://mcp-chatgpt.test/.well-known/openai-apps-challenge')
    );

    expect(response.status).toBe(404);
  });

  test('a request without a bearer token is sent to the metadata', async () => {
    const handle = createHandler(parseConfig(BINDINGS));

    const response = await handle(rpc('tools/list', {}));

    expect(response.status).toBe(401);
    expect(response.headers.get('www-authenticate')).toBe(
      'Bearer resource_metadata="https://mcp-chatgpt.test/.well-known/oauth-protected-resource/mcp"'
    );
  });

  test('publishes the native setup prompt and accepts it with a verified grant', async () => {
    const handle = createHandler(parseConfig(BINDINGS));
    const listing = await handle(rpc('prompts/list', {}, 'user-token'));
    expect((await listing.json()).result.prompts).toEqual([
      expect.objectContaining({ name: 'rox-setup' }),
    ]);

    const prompt = await handle(rpc('prompts/get', { name: 'rox-setup' }, 'user-token'));
    expect((await prompt.json()).result.messages).toEqual([
      expect.objectContaining({
        role: 'user',
        content: expect.objectContaining({
          type: 'text',
          text: expect.stringContaining('rox_onboarding_start'),
        }),
      }),
    ]);
  });

  test('refuses an unverified grant before exposing the setup prompt', async () => {
    vi.stubGlobal('fetch', async () => new Response(null, { status: 401 }));
    const handle = createHandler(parseConfig(BINDINGS));
    const response = await handle(
      rpc('prompts/get', { name: 'rox-setup' }, 'not-an-access-token')
    );
    expect(response.status).toBe(401);
  });

  test('tools/list lists the entity tools with every hint set', async () => {
    const handle = createHandler(parseConfig(BINDINGS));

    const response = await handle(rpc('tools/list', {}, 'user-token'));
    const body = await response.json();
    const documentsDelete = body.result.tools.find(
      (tool: { name: string }) => tool.name === 'documents_delete'
    );

    expect(documentsDelete.annotations).toEqual({
      title: 'documents: delete, overwrite and other irreversible changes',
      readOnlyHint: false,
      destructiveHint: true,
      idempotentHint: false,
      openWorldHint: true,
    });
    expect(documentsDelete.inputSchema.required).toEqual(['op']);
  });

  test('the method grouping lists one tool per operation', async () => {
    const handle = createHandler(
      parseConfig({ ...BINDINGS, TOOL_GROUPING: 'method' })
    );

    const response = await handle(rpc('tools/list', {}, 'user-token'));
    const body = await response.json();
    const names = body.result.tools.map((tool: { name: string }) => tool.name);

    expect(names).toContain('document-permission');
    expect(names).not.toContain('documents_read');
  });

  test.each([
    {
      op: 'Document.permission',
      path: '/entity/document/doc-1/permissions',
      payload: { permission: 'view' },
      result: { permission: 'view' },
    },
    {
      op: 'Document.content',
      path: '/documents/doc-1/text-content',
      payload: { text: '# Synthetic document' },
      result: '# Synthetic document',
    },
  ])('tools/call runs $op as the bearer token', async ({
    op,
    path,
    payload,
    result,
  }) => {
    const requests: {
      method: string;
      url: string;
      authorization: string | null;
    }[] = [];
    stubRoxFetch(
      async (input: Request | string, init?: RequestInit) => {
        const request = new Request(input, init);
        requests.push({
          method: request.method,
          url: request.url,
          authorization: request.headers.get('authorization'),
        });
        return Response.json(payload);
      }
    );
    const handle = createHandler(parseConfig(BINDINGS));

    const response = await handle(
      rpc(
        'tools/call',
        {
          name: 'documents_read',
          arguments: { op, document: 'doc-1' },
        },
        'user-token'
      )
    );
    expect(response.status).toBe(200);
    const body = await response.json();

    expect(requests).toEqual([
      {
        method: 'GET',
        url: `https://storage.test${path}`,
        authorization: 'Bearer user-token',
      },
    ]);
    expect(body.result.structuredContent).toEqual({
      result,
      url: 'https://dev.rox.one/app/md/doc-1',
    });
  });

  describe('shadow policy', () => {
    function capture(grouping: string, mode?: string) {
      const fields: Record<string, unknown> = {};
      const config = parseConfig({
        ...BINDINGS,
        TOOL_GROUPING: grouping,
        EFFECT_POLICY_MODE: mode,
      });
      const handle = createHandler(config, (run) =>
        run({
          setAttr(name, value) {
            fields[name] = value;
          },
        })
      );
      return { handle, fields };
    }

    test('a reviewed entity call still runs once and returns the same result', async () => {
      const requests: string[] = [];
      stubRoxFetch(
        async (input: Request | string, init?: RequestInit) => {
          requests.push(new Request(input, init).url);
          return Response.json({ permission: 'view' });
        }
      );
      const regular = capture('entity');
      const shadow = capture('entity', 'shadow');
      const params = {
        name: 'documents_read',
        arguments: { op: 'Document.permission', document: 'doc-1' },
      };
      const before = await regular.handle(
        rpc('tools/call', params, 'user-token')
      );
      const after = await shadow.handle(
        rpc('tools/call', params, 'user-token')
      );
      expect(await after.json()).toEqual(await before.json());
      expect(requests).toEqual([
        'https://storage.test/entity/document/doc-1/permissions',
        'https://storage.test/entity/document/doc-1/permissions',
      ]);
      expect(
        Object.keys(regular.fields).filter((key) =>
          key.startsWith('mcp.policy.')
        )
      ).toEqual([]);
      expect(shadow.fields).toEqual({
        ...regular.fields,
        'mcp.policy.mode': 'shadow',
        'mcp.policy.version': '2',
        'mcp.policy.decision': 'allow',
        'mcp.policy.reason': 'mapped',
        'mcp.policy.profiles': 'none',
        'mcp.policy.effects': 'access.readPermission',
      });
      expect(shadow.fields['mcp.outcome']).toBe('ok');
    });

    test('a method call records only policy labels and preserves the server refusal', async () => {
      const requests: string[] = [];
      stubRoxFetch(
        async (input: Request | string, init?: RequestInit) => {
          const request = new Request(input, init);
          requests.push(request.method + ' ' + new URL(request.url).pathname);
          return Response.json({ message: 'refused' }, { status: 403 });
        }
      );
      const { handle, fields } = capture('method', 'shadow');
      const response = await handle(
        rpc(
          'tools/call',
          {
            name: 'document-delete',
            arguments: { document: 'doc-1', opts: { permanent: true } },
          },
          'user-token'
        )
      );
      expect((await response.json()).result.structuredContent.error.code).toBe(
        'forbidden'
      );
      expect(requests).toEqual(['DELETE /documents/doc-1/permanent']);
      expect(fields).toEqual({
        'mcp.tool': 'document-delete',
        'mcp.operation': 'Document.delete',
        'mcp.hint': 'delete',
        'mcp.policy.mode': 'shadow',
        'mcp.policy.version': '2',
        'mcp.policy.decision': 'confirm',
        'mcp.policy.reason': 'mapped',
        'mcp.policy.profiles': 'none',
        'mcp.policy.effects': 'document.purge',
        'mcp.outcome': 'forbidden',
      });
    });

    test('invalid arguments have no policy decision and unknown modes fail', async () => {
      expect(() => capture('method', 'invalid')).toThrow('EFFECT_POLICY_MODE');
      const { handle, fields } = capture('method', 'shadow');
      const response = await handle(
        rpc(
          'tools/call',
          {
            name: 'document-delete',
            arguments: { document: 'doc-1', opts: { permanent: 'yes' } },
          },
          'user-token'
        )
      );
      expect((await response.json()).result.structuredContent.error.code).toBe(
        'invalid'
      );
      expect(fields['mcp.outcome']).toBe('invalid');
      expect(fields).not.toHaveProperty(['mcp.policy.decision']);
    });

    test('a setup tool call records its outcome next to the shadow decision', async () => {
      const call = rpc(
        'tools/call',
        { name: 'rox_onboarding_status', arguments: {} },
        'user-token'
      );
      const { handle, fields } = capture('entity', 'shadow');
      await handle(call.clone());
      expect(fields).toEqual({
        'mcp.tool': 'rox_onboarding_status',
        'mcp.policy.mode': 'shadow',
        'mcp.policy.version': '2',
        'mcp.policy.decision': 'deny',
        'mcp.policy.reason': 'unmapped',
        'mcp.policy.profiles': 'none',
        'mcp.outcome': 'ok',
      });

      vi.stubGlobal('fetch', async (input: Request | string, init?: RequestInit) => {
        const { method } = await new Request(input, init).json() as { method: string };
        return method === 'tools/call'
          ? new Response(null, { status: 401 })
          : Response.json({ jsonrpc: '2.0', id: 1, result: { messages: [] } });
      });
      const signedOut = capture('entity', 'shadow');
      await signedOut.handle(call);
      expect(signedOut.fields['mcp.outcome']).toBe('forbidden');
    });
  });

  test('an entity tool with one operation still takes it as op', async () => {
    stubRoxFetch(async () => Response.json([]));
    const handle = createHandler(parseConfig(BINDINGS));

    const response = await handle(
      rpc(
        'tools/call',
        { name: 'pins_read', arguments: { op: 'pins.list' } },
        'user-token'
      )
    );
    const body = await response.json();

    expect(body.result.isError).toBeUndefined();
  });

  test('an op the tool does not offer is an invalid tool result', async () => {
    const handle = createHandler(parseConfig(BINDINGS));

    const response = await handle(
      rpc(
        'tools/call',
        { name: 'documents_read', arguments: { op: 'Document.delete' } },
        'user-token'
      )
    );
    const body = await response.json();

    expect(body.result.isError).toBe(true);
    expect(body.result.structuredContent.error.code).toBe('invalid');
  });

  describe('person tokens', () => {
    type Seen = { url: string; body: unknown };

    /** A Macro that answers as `viewer` and records each request. */
    function stubMacro(viewer: string, respond: (url: string) => unknown) {
      const seen: Seen[] = [];
      stubRoxFetch(
        async (input: Request | string, init?: RequestInit) => {
          const request = new Request(input, init);
          const text = await request.text();
          seen.push({ url: request.url, body: text ? JSON.parse(text) : null });
          if (request.url.endsWith('/user/me'))
            return Response.json({ user_id: viewer });
          if (request.url.endsWith('/user/get_names_with_email'))
            return Response.json({
              names: [
                {
                  id: 'macro|someone@example.com',
                  first_name: 'Some',
                  last_name: 'One',
                },
              ],
            });
          return Response.json(respond(request.url));
        }
      );
      return seen;
    }

    async function call(
      handle: (request: Request) => Promise<Response>,
      name: string,
      args: object,
      bearer = 'user-token'
    ) {
      const response = await handle(
        rpc('tools/call', { name, arguments: args }, bearer)
      );
      return (await response.json()).result;
    }

    const PERMISSION = { op: 'Document.permission', document: 'doc-1' };

    test('results carry tokens, never user ids or emails', async () => {
      stubMacro('macro|viewer@example.com', () => ({
        permission: 'view',
        owner_id: 'macro|someone@example.com',
        shared_with: ['macro|other@example.com', 'someone@example.com'],
        'macro|someone@example.com': 'a key',
        text: 'Ping <m-user-mention>{"userId":"macro|someone@example.com","email":"someone@example.com"}</m-user-mention> or mail someone@example.com.',
      }));
      const handle = createHandler(parseConfig(BINDINGS));

      const result = await call(handle, 'documents_read', PERMISSION);
      const out = result.structuredContent.result;

      expect(JSON.stringify(result)).not.toMatch(/@|macro\|/);
      expect(out.owner_id).toMatch(/^person_u_[\w-]+$/);
      // One person, one token body, in every place and form.
      const body = out.owner_id.slice('person_u_'.length);
      expect(out.shared_with[1]).toBe(`person_e_${body}`);
      expect(out.text).toContain(
        `<m-user-mention>{"userId":"person_u_${body}","email":"person_e_${body}"}</m-user-mention>`
      );
      expect(out[`person_u_${body}`]).toBe('a key');
    });

    test('a token passed back reaches Macro as the id it replaced', async () => {
      const seen = stubMacro('macro|viewer@example.com', () => ({
        owner_id: 'macro|someone@example.com',
      }));
      const handle = createHandler(parseConfig(BINDINGS));
      const { owner_id } = (await call(handle, 'documents_read', PERMISSION))
        .structuredContent.result;

      seen.length = 0;
      await call(handle, 'tasks_write', {
        op: 'tasks.create',
        opts: {
          name: `Follow up with ${owner_id}`,
          assignees: [owner_id],
        },
      });

      const sent = JSON.stringify(seen);
      expect(sent).toContain('"macro|someone@example.com"');
      expect(sent).toContain('Follow up with macro|someone@example.com');
      expect(sent).not.toContain('person_');
    });

    test("a token doesn't open for another user", async () => {
      stubMacro('macro|viewer@example.com', () => ({
        owner_id: 'macro|someone@example.com',
      }));
      const handle = createHandler(parseConfig(BINDINGS));
      const { owner_id } = (await call(handle, 'documents_read', PERMISSION))
        .structuredContent.result;

      stubMacro('macro|stranger@example.com', () => ({}));
      const looked = await call(
        handle,
        'people_read',
        { tokens: [owner_id] },
        'stranger-token'
      );
      const passed = await call(
        handle,
        'documents_read',
        { ...PERMISSION, document: owner_id },
        'stranger-token'
      );

      expect(JSON.stringify(looked)).not.toContain('someone');
      expect(looked.structuredContent.people[0].error).toBeTruthy();
      expect(passed.isError).toBe(true);
      expect(passed.structuredContent.error.code).toBe('invalid');
    });

    test('a forged token is refused before Macro is called', async () => {
      const seen = stubMacro('macro|viewer@example.com', () => ({}));
      const handle = createHandler(parseConfig(BINDINGS));

      const result = await call(handle, 'documents_read', {
        ...PERMISSION,
        document: `person_u_${'A'.repeat(60)}`,
      });

      expect(result.structuredContent.error.code).toBe('invalid');
      expect(seen.some((request) => request.url.includes('/entity/'))).toBe(
        false
      );
    });

    test('people_read exchanges tokens for name and email', async () => {
      stubMacro('macro|viewer@example.com', () => ({
        owner_id: 'macro|someone@example.com',
        cc: 'outside@example.org',
      }));
      const handle = createHandler(parseConfig(BINDINGS));
      const { owner_id, cc } = (
        await call(handle, 'documents_read', PERMISSION)
      ).structuredContent.result;

      const result = await call(handle, 'people_read', {
        tokens: [owner_id, cc],
      });

      expect(result.structuredContent.people).toEqual([
        { token: owner_id, name: 'Some One', email: 'someone@example.com' },
        { token: cc, email: 'outside@example.org' },
      ]);
    });

    test('people_read is listed last, read-only', async () => {
      const handle = createHandler(parseConfig(BINDINGS));

      const body = await (
        await handle(rpc('tools/list', {}, 'user-token'))
      ).json();
      const people = body.result.tools.find(
        (tool: { name: string }) => tool.name === 'people_read'
      );

      expect(body.result.tools.at(-1).name).toBe('people_read');
      expect(people.annotations).toMatchObject({
        readOnlyHint: true,
        openWorldHint: false,
      });
    });

    test('a deployed env without PERSON_TOKEN_KEY fails loudly', () => {
      const { PERSON_TOKEN_KEY: _, ...withoutKey } = BINDINGS;
      expect(() => parseConfig(withoutKey)).toThrow('PERSON_TOKEN_KEY');
      expect(() =>
        parseConfig({ ...withoutKey, PERSON_TOKEN_KEY: 'short' })
      ).toThrow('PERSON_TOKEN_KEY');
      expect(() =>
        parseConfig({ ...withoutKey, ROX_ENV: 'local' })
      ).not.toThrow();
    });

    test('a token in event arguments reaches Macro as the id it replaced', async () => {
      const seen = stubMacro('macro|viewer@example.com', (url) =>
        url === 'https://auth.test/mcp'
          ? {
              jsonrpc: '2.0',
              id: 1,
              result: {
                id: 'sub-1',
                refreshBefore: '2027-01-01T00:00:00Z',
                cursor: null,
                truncated: false,
                _meta: { 'com.macro/eventsProfile': 'chatgpt' },
              },
            }
          : { owner_id: 'macro|someone@example.com' }
      );
      const handle = createHandler(parseConfig(BINDINGS));
      const { owner_id } = (await call(handle, 'documents_read', PERMISSION))
        .structuredContent.result;

      seen.length = 0;
      const response = await handle(
        rpc(
          'events/subscribe',
          {
            name: 'message.posted',
            arguments: { actor: owner_id },
            delivery: {
              mode: 'webhook',
              url: 'https://chatgpt.test/hook',
              secret: 'whsec_secret',
            },
            cursor: null,
          },
          'user-token'
        )
      );

      expect((await response.json()).result.id).toBe('sub-1');
      const sent = seen.find(({ url }) => url === 'https://auth.test/mcp');
      expect(sent?.body).toMatchObject({
        method: 'com.macro/chatgpt/events/subscribe',
        params: { arguments: { actor: 'macro|someone@example.com' } },
      });
    });
  });
});

describe('MCP Events', () => {
  type Forwarded = { headers: Headers; body: unknown };

  /** The public MCP server, answering every forwarded request with `answer`. */
  function stubPublicMcp(answer: () => Response) {
    const forwarded: Forwarded[] = [];
    vi.stubGlobal(
      'fetch',
      async (input: Request | string, init?: RequestInit) => {
        const request = new Request(input, init);
        expect(request.url).toBe('https://auth.test/mcp');
        forwarded.push({
          headers: request.headers,
          body: await request.json(),
        });
        return answer();
      }
    );
    return forwarded;
  }

  /** What the public MCP server adds to a result answered in ChatGPT's profile. */
  const PROFILE_META = { _meta: { 'com.macro/eventsProfile': 'chatgpt' } };

  const LISTED = {
    events: [
      {
        name: 'message.mentioned',
        description: 'Someone mentioned a person or group in a message.',
        delivery: ['webhook'],
        inputSchema: { type: 'object' },
        payloadSchema: { type: 'object' },
      },
    ],
  };

  const INITIALIZE = {
    protocolVersion: '2025-06-18',
    capabilities: {},
    clientInfo: { name: 'openai-mcp', version: '1.0.0' },
  };

  test('initialize advertises the events capability at the top level where the public MCP server lists events', async () => {
    const forwarded = stubPublicMcp(() =>
      Response.json({
        jsonrpc: '2.0',
        id: 1,
        result: { ...LISTED, ...PROFILE_META },
      })
    );
    const handle = createHandler(parseConfig(BINDINGS));

    const response = await handle(rpc('initialize', INITIALIZE, 'user-token'));

    expect((await response.json()).result.capabilities).toEqual({
      tools: {},
      events: {},
    });
    expect(forwarded.map(({ headers }) => headers.get('mcp-method'))).toEqual(
      ['com.macro/chatgpt/events/list']
    );
  });

  test.each([
    [
      'refuses events/list (rollout off or unreadable)',
      () =>
        Response.json({
          jsonrpc: '2.0',
          id: 1,
          error: { code: -32601, message: 'com.macro/chatgpt/events/list' },
        }),
    ],
    ['fails', () => new Response('unavailable', { status: 503 })],
    [
      'answers outside ChatGPT\'s profile',
      () => Response.json({ jsonrpc: '2.0', id: 1, result: LISTED }),
    ],
  ])(
    'initialize leaves the events capability out when the public MCP server %s',
    async (_, answer) => {
      stubPublicMcp(answer);
      const handle = createHandler(parseConfig(BINDINGS));

      const response = await handle(
        rpc('initialize', INITIALIZE, 'user-token')
      );

      expect(response.status).toBe(200);
      expect((await response.json()).result.capabilities).toEqual({
        tools: {},
      });
    }
  );

  test('initialize leaves the events capability out when the public MCP server does not answer in time', async () => {
    // The probe's deadline, already passed.
    const timeout = vi
      .spyOn(AbortSignal, 'timeout')
      .mockImplementation(() => AbortSignal.abort());
    vi.stubGlobal(
      'fetch',
      (_input: Request | string, init?: RequestInit) =>
        new Promise((_resolve, reject) => {
          const signal = init?.signal;
          if (signal?.aborted) reject(signal.reason);
          signal?.addEventListener('abort', () => reject(signal.reason));
        })
    );
    const handle = createHandler(parseConfig(BINDINGS));

    const response = await handle(rpc('initialize', INITIALIZE, 'user-token'));

    expect(timeout).toHaveBeenCalledWith(5_000);
    expect((await response.json()).result.capabilities).toEqual({
      tools: {},
    });
    timeout.mockRestore();
  });

  test('an initialize too large to peek at makes no probe and offers tools only', async () => {
    const forwarded = stubPublicMcp(() =>
      Response.json({
        jsonrpc: '2.0',
        id: 1,
        result: { ...LISTED, ...PROFILE_META },
      })
    );
    const handle = createHandler(parseConfig(BINDINGS));

    const response = await handle(
      rpc(
        'initialize',
        {
          ...INITIALIZE,
          clientInfo: { name: 'x'.repeat(70 * 1024), version: '1.0.0' },
        },
        'user-token'
      )
    );

    expect(forwarded).toHaveLength(0);
    expect((await response.json()).result.capabilities).toEqual({
      tools: {},
    });
  });

  test('initialize with a bearer the public MCP server refuses asks to sign in again', async () => {
    stubPublicMcp(() => new Response('', { status: 401 }));
    const handle = createHandler(parseConfig(BINDINGS));

    const response = await handle(rpc('initialize', INITIALIZE, 'user-token'));

    expect(response.status).toBe(401);
    expect(response.headers.get('www-authenticate')).toContain('Bearer');
  });

  test('only initialize asks the public MCP server about events', async () => {
    const forwarded = stubPublicMcp(() => new Response('', { status: 500 }));
    const handle = createHandler(parseConfig(BINDINGS));

    await handle(rpc('tools/list', {}, 'user-token'));

    expect(forwarded).toHaveLength(0);
  });

  test('events/list is answered by the public MCP server as the bearer, in the ChatGPT profile', async () => {
    const forwarded = stubPublicMcp(() =>
      Response.json({
        jsonrpc: '2.0',
        id: 1,
        result: { ...LISTED, ...PROFILE_META },
      })
    );
    const handle = createHandler(parseConfig(BINDINGS));

    const response = await handle(
      rpc('events/list', { _meta: { 'openai/locale': 'en' } }, 'user-token')
    );

    // The profile marker is checked and removed.
    expect((await response.json()).result).toEqual(LISTED);
    expect(forwarded).toHaveLength(1);
    const { headers, body } = forwarded[0] ?? {};
    expect(headers?.get('authorization')).toBe('Bearer user-token');
    expect(headers?.get('mcp-protocol-version')).toBe('2026-07-28');
    expect(headers?.get('mcp-method')).toBe('com.macro/chatgpt/events/list');
    expect(headers?.has('mcp-name')).toBe(false);
    // ChatGPT's own _meta stays here; the request carries the 2026-07-28
    // metadata the public MCP server requires in place of initialize.
    expect(body).toEqual({
      jsonrpc: '2.0',
      id: 1,
      method: 'com.macro/chatgpt/events/list',
      params: {
        _meta: {
          'io.modelcontextprotocol/protocolVersion': '2026-07-28',
          'io.modelcontextprotocol/clientCapabilities': {
            extensions: { 'io.modelcontextprotocol/events': {} },
          },
        },
      },
    });
  });

  test('a refusal keeps its code, message and data', async () => {
    stubPublicMcp(() =>
      Response.json({
        jsonrpc: '2.0',
        id: 1,
        error: {
          code: -32015,
          message: 'The callback did not echo the challenge',
          data: { reason: 'challenge_failed' },
        },
      })
    );
    const handle = createHandler(parseConfig(BINDINGS));

    const response = await handle(
      rpc(
        'events/subscribe',
        {
          name: 'message.posted',
          arguments: {},
          delivery: {
            mode: 'webhook',
            url: 'https://chatgpt.test/hook',
            secret: 'whsec_secret',
          },
          cursor: null,
        },
        'user-token'
      )
    );

    expect((await response.json()).error).toEqual({
      code: -32015,
      message: 'The callback did not echo the challenge',
      data: { reason: 'challenge_failed' },
    });
  });

  test('unsubscribe relays the empty result', async () => {
    const forwarded = stubPublicMcp(() =>
      Response.json({ jsonrpc: '2.0', id: 1, result: { ...PROFILE_META } })
    );
    const handle = createHandler(parseConfig(BINDINGS));

    const response = await handle(
      rpc(
        'events/unsubscribe',
        {
          name: 'message.posted',
          arguments: {},
          delivery: { url: 'https://chatgpt.test/hook' },
        },
        'user-token'
      )
    );

    expect((await response.json()).result).toEqual({});
    const { headers } = forwarded[0] ?? {};
    expect(headers?.get('mcp-method')).toBe(
      'com.macro/chatgpt/events/unsubscribe'
    );
    expect(headers?.get('mcp-name')).toBe('message.posted');
  });

  test('an answer without the ChatGPT profile is refused, not relayed', async () => {
    // The second guard: an answer that does not name ChatGPT's profile is
    // not relayed, whatever answered it.
    stubPublicMcp(() =>
      Response.json({
        jsonrpc: '2.0',
        id: 1,
        result: {
          resultType: 'complete',
          id: 'sub-1',
          refreshBefore: '2027-01-01T00:00:00Z',
          cursor: null,
          truncated: false,
        },
      })
    );
    const handle = createHandler(parseConfig(BINDINGS));

    const response = await handle(
      rpc(
        'events/subscribe',
        {
          name: 'message.posted',
          arguments: {},
          delivery: {
            mode: 'webhook',
            url: 'https://chatgpt.test/hook',
            secret: 'whsec_secret',
          },
          cursor: null,
        },
        'user-token'
      )
    );

    const body = await response.json();
    expect(body.result).toBeUndefined();
    expect(body.error.code).toBe(-32603);
  });

  test('the callback URL and secret are forwarded as sent, even when token-shaped', async () => {
    const forwarded = stubPublicMcp(() =>
      Response.json({
        jsonrpc: '2.0',
        id: 1,
        result: {
          id: 'sub-1',
          refreshBefore: '2027-01-01T00:00:00Z',
          cursor: null,
          truncated: false,
          ...PROFILE_META,
        },
      })
    );
    const handle = createHandler(parseConfig(BINDINGS));
    // A path segment shaped like a person token this server never issued.
    const url = `https://chatgpt.test/hook/person_u_${'A'.repeat(40)}`;

    const response = await handle(
      rpc(
        'events/subscribe',
        {
          name: 'message.posted',
          arguments: {},
          delivery: { mode: 'webhook', url, secret: 'whsec_secret' },
          cursor: null,
        },
        'user-token'
      )
    );

    expect((await response.json()).result.id).toBe('sub-1');
    expect(forwarded[0]?.body).toMatchObject({
      params: {
        delivery: { mode: 'webhook', url, secret: 'whsec_secret' },
      },
    });
  });

  test('a bearer the public MCP server refuses is answered with a 401', async () => {
    const forwarded = stubPublicMcp(
      () =>
        new Response(JSON.stringify({ error: 'invalid_token' }), {
          status: 401,
          headers: { 'www-authenticate': 'Bearer error="invalid_token"' },
        })
    );
    const handle = createHandler(parseConfig(BINDINGS));

    for (const [method, params] of [
      ['events/list', {}],
      [
        'events/subscribe',
        {
          name: 'message.posted',
          arguments: {},
          delivery: {
            mode: 'webhook',
            url: 'https://chatgpt.test/hook',
            secret: 'whsec_secret',
          },
        },
      ],
    ] as const) {
      const response = await handle(rpc(method, params, 'expired-token'));

      expect(response.status).toBe(401);
      expect(response.headers.get('www-authenticate')).toBe(
        'Bearer resource_metadata="https://mcp-chatgpt.test/.well-known/oauth-protected-resource/mcp"'
      );
    }
    expect(forwarded).toHaveLength(2);
  });

  test('a bearer Macro refuses while opening a person token is answered with a 401', async () => {
    const asked: string[] = [];
    vi.stubGlobal(
      'fetch',
      async (input: Request | string, init?: RequestInit) => {
        const request = new Request(input, init);
        asked.push(new URL(request.url).pathname);
        return new Response(JSON.stringify({ error: 'invalid_token' }), {
          status: 401,
        });
      }
    );
    const handle = createHandler(parseConfig(BINDINGS));

    const response = await handle(
      rpc(
        'events/subscribe',
        {
          name: 'message.mentioned',
          arguments: { ids: [`person_u_${'A'.repeat(40)}`] },
          delivery: {
            mode: 'webhook',
            url: 'https://chatgpt.test/hook',
            secret: 'whsec_secret',
          },
        },
        'expired-token'
      )
    );

    expect(response.status).toBe(401);
    expect(response.headers.get('www-authenticate')).toBe(
      'Bearer resource_metadata="https://mcp-chatgpt.test/.well-known/oauth-protected-resource/mcp"'
    );
    // Refused while looking up the viewer, before anything reached /mcp.
    expect(asked).toEqual(['/user/me']);
  });

  test('an answer that is not JSON-RPC is an internal error', async () => {
    stubPublicMcp(() => new Response('bad gateway', { status: 502 }));
    const handle = createHandler(parseConfig(BINDINGS));

    const response = await handle(rpc('events/list', {}, 'user-token'));

    expect((await response.json()).error.code).toBe(-32603);
  });
});

describe('operation profiles', () => {
  const bearer = 'mak_test';
  const other = 'mak_other';
  const document = '00000000-0000-4000-8000-000000000001';
  const channel = '00000000-0000-4000-8000-000000000002';
  const requestId = '00000000-0000-4000-8000-000000000003';
  const hash = (value: string) =>
    createHash('sha256').update(value).digest('base64');
  const profile = {
    bearerHash: hash(bearer),
    operations: [
      'Document.permission',
      'Document.delete',
      'pins.list',
      'Document.content',
    ],
    approval: { channel, key: btoa('s'.repeat(32)) },
  };
  const read = {
    name: 'documents_read',
    arguments: { op: 'Document.permission', document },
  };
  const purge = {
    name: 'document-delete',
    arguments: { document, opts: { permanent: true } },
  };
  const forbidden = {
    isError: true,
    structuredContent: { error: { code: 'forbidden' } },
  };

  function setup(entries: object[], grouping = 'entity', mode = 'enforce') {
    const fields: Record<string, unknown> = {};
    const config = parseConfig({
      ...BINDINGS,
      TOOL_GROUPING: grouping,
      EFFECT_POLICY_MODE: mode,
      EFFECT_POLICY_PROFILES: JSON.stringify(entries),
    });
    const handle = createHandler(config, (run) =>
      run({
        setAttr(name, value) {
          fields[name] = value;
        },
      })
    );
    return {
      fields,
      async call(params: object, token = bearer) {
        const response = await handle(rpc('tools/call', params, token));
        return (await response.json()).result;
      },
    };
  }

  test('a new binding set cannot reuse a previous policy in the same isolate', async () => {
    const fetch = vi.fn(async () => Response.json({ permission: 'view' }));
    stubRoxFetch(fetch);
    const enabled = {
      ...BINDINGS,
      EFFECT_POLICY_MODE: 'enforce',
      EFFECT_POLICY_PROFILES: JSON.stringify([profile]),
    };
    const revoked = {
      ...enabled,
      EFFECT_POLICY_PROFILES: JSON.stringify([{ ...profile, operations: [] }]),
    };
    const request = () => rpc('tools/call', read, bearer);
    expect(handlerFor(enabled)).toBe(handlerFor({ ...enabled }));
    for (const env of [BINDINGS, enabled]) {
      const result = await handlerFor(env)(request());
      expect((await result.json()).result.isError).toBeUndefined();
    }
    const denied = await handlerFor(revoked)(request());
    expect((await denied.json()).result).toMatchObject(forbidden);
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  test('requires well formed, unique profiles and keeps secrets out of diagnostics', () => {
    expect(() =>
      parseConfig({ ...BINDINGS, EFFECT_POLICY_MODE: 'enforce' })
    ).toThrow('EFFECT_POLICY_PROFILES');
    for (const entries of [
      [],
      [profile, profile],
      [{ ...profile, bearerHash: bearer }],
      [{ ...profile, operations: ['x', 'x'] }],
      [{ ...profile, approval: { channel, key: 'invalid' } }],
      [{ ...profile, admin: true }],
    ]) {
      expect(() => setup(entries)).toThrow(
        'Invalid or duplicate policy profiles'
      );
      expect(() => setup(entries)).not.toThrow(profile.approval.key);
    }
    expect(() =>
      parseConfig({ ...BINDINGS, EFFECT_POLICY_PROFILES: '{' })
    ).toThrow('Invalid or duplicate policy profiles');
  });

  test('enforces exact names, rejects spoofed identity and never grants from proposals', async () => {
    const fetch = vi.fn(async () => Response.json({ permission: 'view' }));
    stubRoxFetch(fetch);
    const { call, fields } = setup([profile]);
    expect(
      await call({ ...read, _meta: { bearerHash: hash(bearer) } }, other)
    ).toMatchObject(forbidden);
    expect(fields['mcp.policy.reason']).toBe('profile');
    expect(
      await call({
        name: 'documents_write',
        arguments: { op: 'Document.restore', document },
      })
    ).toMatchObject(forbidden);
    expect(
      await call({ name: 'pins_read', arguments: { op: 'pins.list' } })
    ).toMatchObject(forbidden);
    expect(fields['mcp.policy.reason']).toBe('unmapped');
    expect(
      await call({
        name: 'people_read',
        arguments: { tokens: ['person_u_example'] },
      })
    ).toMatchObject(forbidden);
    expect(
      await call({
        name: 'documents_read',
        arguments: { op: 'Document.content', document },
      })
    ).toMatchObject(forbidden);
    expect(fields['mcp.policy.decision']).toBe('confirm');
    expect(fetch).not.toHaveBeenCalled();
    expect(await call(read)).toMatchObject({
      structuredContent: { result: { permission: 'view' } },
    });
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(fields['mcp.policy.decision']).toBe('allow');
    expect(JSON.stringify(fields)).not.toContain(document);
    expect(JSON.stringify(fields)).not.toContain(profile.bearerHash);
  });

  test('shadow predicts a missing grant without blocking or asking for approval', async () => {
    const fetch = vi.fn(async () => Response.json({}));
    stubRoxFetch(fetch);
    const { call, fields } = setup([profile], 'method', 'shadow');
    expect((await call(purge, other)).isError).toBeUndefined();
    expect(fields['mcp.policy.reason']).toBe('profile');
    expect((await call(purge)).isError).toBeUndefined();
    expect(fields['mcp.policy.decision']).toBe('confirm');
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  test('shadow names the profile revision without its approval key', async () => {
    stubRoxFetch(async () => Response.json({}));
    async function revision(entries: object[]) {
      const { call, fields } = setup(entries, 'method', 'shadow');
      await call(purge);
      return fields['mcp.policy.profiles'];
    }
    const base = await revision([profile]);
    expect(base).toMatch(/^[0-9a-f]{12}$/);
    expect(
      await revision([{ ...profile, approval: { channel, key: btoa('t'.repeat(32)) } }])
    ).toBe(base);
    expect(
      await revision([{ ...profile, operations: ['Document.delete'] }])
    ).not.toBe(base);
  });

  test('shadow predicts a setup tool the way enforce runs it', async () => {
    const status = { name: 'rox_onboarding_status', arguments: {} };
    const listed = { ...profile, operations: ['rox_onboarding_status'] };
    const enforce = setup([listed]);
    expect((await enforce.call(status)).isError).toBeUndefined();
    expect(await enforce.call(status, other)).toMatchObject(forbidden);

    const shadow = setup([listed], 'entity', 'shadow');
    await shadow.call(status);
    expect(shadow.fields).toMatchObject({
      'mcp.policy.decision': 'allow',
      'mcp.policy.reason': 'profile',
      'mcp.outcome': 'ok',
    });
    await shadow.call(status, other);
    expect(shadow.fields).toMatchObject({
      'mcp.policy.decision': 'deny',
      'mcp.policy.reason': 'profile',
      'mcp.outcome': 'ok',
    });
  });

  test('restricts individual branches and refuses unconfigured confirmations', async () => {
    const fetch = vi.fn(async () => Response.json({}));
    stubRoxFetch(fetch);
    const restricted = setup(
      [{ ...profile, effects: ['document.trash'] }],
      'method'
    );
    const noApproval = setup([{ ...profile, approval: undefined }], 'method');
    expect(await restricted.call(purge)).toMatchObject(forbidden);
    expect(restricted.fields['mcp.policy.reason']).toBe('profile');
    expect(await noApproval.call(purge)).toMatchObject(forbidden);
    expect(
      await setup([profile], 'method').call({
        ...purge,
        arguments: { ...purge.arguments, document: 'unverified' },
      })
    ).toMatchObject(forbidden);
    expect(fetch).not.toHaveBeenCalled();
    expect(
      (
        await restricted.call({
          name: 'document-delete',
          arguments: { document },
        })
      ).isError
    ).toBeUndefined();
    expect(fetch).toHaveBeenCalledTimes(1);
  });

  test('only the same agent, profile, request and permanent target may spend once', async () => {
    const requests: string[] = [];
    const cards: unknown[] = [];
    const route = '/agent-approvals/agent/requests';
    const state = {
      requestId,
      danger: 'delete_data',
      expiresAt: '2030-01-01T00:00:00Z',
    };
    let approved = false;
    let used = false;
    stubRoxFetch(
      async (input: Request | string, init?: RequestInit) => {
        const request = new Request(input, init);
        const path = new URL(request.url).pathname;
        requests.push(request.method + ' ' + path);
        if (path === route) {
          cards.push(await request.json());
          return Response.json({ ...state, status: 'open' }, { status: 201 });
        }
        if (path === route + '/' + requestId + '/use') {
          if (!approved || used)
            return Response.json(
              { code: used ? 'already_used' : 'not_approved' },
              { status: 409 }
            );
          used = true;
          return Response.json({
            ...state,
            status: 'approved',
            usedAt: '2029-12-31T23:59:00Z',
          });
        }
        return Response.json({});
      }
    );
    const { call, fields } = setup(
      [profile, { ...profile, bearerHash: hash(other) }],
      'method'
    );
    const pending = await call(purge);
    expect(pending).toMatchObject(forbidden);
    const receipt = pending._meta['rox/approval'];
    expect(receipt).toMatchObject({ requestId, signature: expect.any(String) });
    expect(fields['mcp.outcome']).toBe('confirmation_required');
    expect(cards).toEqual([
      expect.objectContaining({
        channelId: channel,
        danger: 'delete_data',
        purpose: expect.stringContaining(document),
      }),
    ]);
    expect(JSON.stringify(pending.structuredContent)).not.toContain(
      receipt.signature
    );
    const retry = { ...purge, _meta: pending._meta };
    expect(await call(retry, other)).toMatchObject(forbidden);
    expect(
      await call({
        ...retry,
        arguments: { ...purge.arguments, document: channel },
      })
    ).toMatchObject(forbidden);
    expect(await call({ ...retry, arguments: { document } })).toMatchObject(
      forbidden
    );
    expect(
      await call({
        ...retry,
        _meta: { 'rox/approval': { ...receipt, requestId: channel } },
      })
    ).toMatchObject(forbidden);
    expect(
      await call({ ...retry, _meta: { 'rox/approval': { requestId } } })
    ).toMatchObject(forbidden);
    const changed = setup(
      [{ ...profile, operations: ['Document.delete'] }],
      'method'
    );
    expect(await changed.call(retry)).toMatchObject(forbidden);
    expect(requests).toEqual(['POST ' + route]);
    expect(await call(retry)).toMatchObject(forbidden);
    approved = true;
    const results = await Promise.all([call(retry), call(retry)]);
    expect(results.filter((result) => !result.isError)).toHaveLength(1);
    expect(results.find((result) => result.isError)).toMatchObject(forbidden);
    expect(await call(retry)).toMatchObject(forbidden);
    expect(
      requests.filter((r) => r === 'POST ' + route + '/' + requestId + '/use')
    ).toHaveLength(4);
    expect(requests.filter((r) => r.startsWith('DELETE '))).toEqual([
      'DELETE /documents/' + document + '/permanent',
    ]);
    expect(JSON.stringify(fields)).not.toContain(receipt.signature);
  });
});

describe('check-deploy-secrets', () => {
  const originalArgv = process.argv;

  beforeEach(() => {
    vi.resetModules();
    listDeploySecrets.mockReset();
    readWranglerConfig.mockReset();
    process.argv = ['node', 'check-deploy-secrets.mjs', 'prod'];
    vi.spyOn(console, 'log').mockImplementation(() => {});
  });

  afterEach(() => {
    process.argv = originalArgv;
    vi.restoreAllMocks();
  });

  test('requires EFFECT_POLICY_PROFILES in enforce mode and only PERSON_TOKEN_KEY in shadow or off', async () => {
    readWranglerConfig.mockReturnValue({
      vars: { EFFECT_POLICY_MODE: 'enforce' },
    });
    listDeploySecrets.mockReturnValue(
      JSON.stringify([{ name: 'PERSON_TOKEN_KEY' }])
    );
    await expect(import('../scripts/check-deploy-secrets.mjs')).rejects.toThrow(
      'Missing EFFECT_POLICY_PROFILES in prod'
    );

    vi.resetModules();
    listDeploySecrets.mockReturnValue(
      JSON.stringify([
        { name: 'PERSON_TOKEN_KEY' },
        { name: 'EFFECT_POLICY_PROFILES' },
      ])
    );
    await expect(
      import('../scripts/check-deploy-secrets.mjs')
    ).resolves.toBeDefined();
    expect(listDeploySecrets).toHaveBeenLastCalledWith(
      'bunx',
      ['wrangler', 'secret', 'list', '--env', 'prod'],
      { encoding: 'utf8' }
    );

    for (const mode of ['off', 'shadow']) {
      vi.resetModules();
      readWranglerConfig.mockReturnValue({
        vars: { EFFECT_POLICY_MODE: mode },
      });
      listDeploySecrets.mockReturnValue(
        JSON.stringify([{ name: 'PERSON_TOKEN_KEY' }])
      );
      await expect(
        import('../scripts/check-deploy-secrets.mjs')
      ).resolves.toBeDefined();
    }
  });
});
