import { createNoopLiveSyncSource } from '@rox-one/collaboration/collab/source';
import { markdownToLoroSnapshot } from '@rox-one/lexical-core/markdown-loro-snapshot';
import { LoroDoc } from 'loro-crdt';
import { okAsync } from 'neverthrow';
import {
  afterAll,
  afterEach,
  beforeAll,
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from 'vitest';
import { DocumentEditor } from '../ai-editing/editor/document-editor';
import type { CodeRunner } from '../ai-editing/runtime';
import { fakeGateway, type GatewayRequest } from '../gateway-test-fixtures';
import { TurnQueue } from '../turn-queue';

const sync = vi.hoisted(() => ({ source: vi.fn() }));
vi.mock('../sources', async (original) => ({
  ...(await original<typeof import('../sources')>()),
  createWorkerSyncSource: sync.source,
}));
// The QuickJS wasm import only resolves in workerd.
const runInSandbox: CodeRunner = (validIds, code, snippets) => {
  const refs = Array.from({ length: 128 }, () => crypto.randomUUID());
  const editor = new DocumentEditor({ validIds, refs });
  new Function('editor', 'snippets', code)(editor, snippets ?? {});
  return editor.drain();
};
vi.mock('../sandbox', () => ({ runInSandbox }));
const { default: edit, buildModels } = await import('./edit');

const DOC = 'doc-1';
/** Named by every request, and never to be called with the gateway on. */
const VENDOR = [{ provider: 'anthropic', model: 'claude-test' }];
const REPLACE_Q3 = (paragraph: string) => ({
  code: `editor.replace('${paragraph}', 'Q3', 'Q4')`,
  snippets: [],
});

let gateway: Awaited<ReturnType<typeof fakeGateway>>;
let server: LoroDoc;

beforeAll(async () => {
  gateway = await fakeGateway();
});
afterAll(() => gateway.close());

beforeEach(async () => {
  const snapshot = (await markdownToLoroSnapshot('Ship in Q3.'))!;
  server = new LoroDoc();
  server.import(snapshot);
  sync.source.mockReturnValue({
    ...createNoopLiveSyncSource(DOC),
    doInitialSync: () => okAsync({ snapshot, awareness: new Uint8Array() }),
    pushUpdate: async (updates: Uint8Array[]) => {
      for (const update of updates) server.import(update);
      return true;
    },
  });
  vi.spyOn(console, 'error').mockImplementation(() => {});
});
afterEach(() => vi.restoreAllMocks());

const queue = new TurnQueue();
const post = (body: object) =>
  edit.request(
    '/',
    {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({
        documentId: DOC,
        documentToken: 'token',
        prompt: 'move it to Q4',
        typingAnimations: false,
        ...body,
      }),
    },
    {
      ROX_API_KEY: 'test-key',
      ROX_API_BASE: gateway.url,
      SYNC_WS_BASE: 'ws://127.0.0.1:1',
      DOCUMENT_TURN: {
        idFromName: (name: string) => name,
        get: () => ({
          take: (holder: string, waitMs: number) => queue.take(holder, waitMs),
          renew: async (holder: string) => queue.renew(holder),
          release: async (holder: string) => queue.release(holder),
        }),
      },
    }
  );
const fast = { mode: 'fast', propagate: false, models: { fast: VENDOR } };
const supervised = {
  mode: 'supervised',
  models: { supervisor: VENDOR, interpret: VENDOR, coding: VENDOR },
};

const paragraphIn = ({ body }: GatewayRequest) =>
  JSON.stringify(body.messages.find(({ role }) => role === 'user')).match(
    /<p id=\\"([^"\\]+)\\"/
  )![1]!;
const tools = ({ body }: GatewayRequest) =>
  (body.tools ?? []).map((tool) => tool.function.name);
const documentText = () => JSON.stringify(server.toJSON());

describe('POST /edit through the Rox gateway', () => {
  it('runs a fast edit on the gateway model with no vendor key set', async () => {
    gateway.reply((request) => ({
      tool: 'runCode',
      input: REPLACE_Q3(paragraphIn(request)),
    }));

    const response = await post(fast);

    expect(response.status).toBe(200);
    const { ok, ops } = (await response.json()) as { ok: boolean; ops: [] };
    expect(ok).toBe(true);
    expect(ops).toMatchObject([{ kind: 'replaceText', find: 'Q3', to: 'Q4' }]);
    // `propagate: false` leaves the document to the caller.
    expect(documentText()).toContain('Ship in Q3.');
    expect(gateway.requests).toHaveLength(1);
    const [{ path, authorization, body }] = gateway.requests as [
      GatewayRequest,
    ];
    expect(path).toBe('/v1/chat/completions');
    expect(authorization).toBe('Bearer test-key');
    expect(body.model).toBe('rox-r1-max');
    expect(body.max_tokens ?? body.max_completion_tokens).toBe(16_000);
    expect(body.tool_choice).toBe('required');
  });

  it('runs every role of a supervised edit on the gateway and stores the edit', async () => {
    const roles: string[] = [];
    gateway.reply((request) => {
      const names = tools(request);
      const answered = request.body.messages.at(-1)!.role === 'tool';
      if (names.includes('dispatch')) {
        roles.push(request.body.stream ? 'supervisor (stream)' : 'supervisor');
        if (answered) return { text: 'Moved the date to Q4.' };
        const paragraph = paragraphIn(request);
        return {
          tool: 'dispatch',
          input: { editing_instruction: `In ${paragraph} replace Q3 with Q4` },
        };
      }
      if (names.includes('runCode')) {
        roles.push('coder');
        return answered
          ? { text: 'Done.' }
          : { tool: 'runCode', input: REPLACE_Q3(paragraphIn(request)) };
      }
      roles.push('interpreter');
      return { text: 'Change the quarter to Q4.' };
    });

    const response = await post(supervised);

    expect(await response.json()).toMatchObject({
      ok: true,
      ops: [{ kind: 'replaceText', find: 'Q3', to: 'Q4' }],
    });
    expect(documentText()).toContain('Ship in Q4.');
    expect(new Set(roles)).toEqual(
      new Set(['interpreter', 'supervisor (stream)', 'coder'])
    );
    for (const { body } of gateway.requests)
      expect(body.model).toBe('rox-r1-max');
  });

  it.each([
    [401, { error: { code: 'AUTH_002', message: 'no' } }, 'ai_unavailable'],
    [402, { error: { message: 'spending limit' } }, 'ai_unavailable'],
    [302, {}, 'ai_unavailable'],
  ])(
    'answers 503 with a code when the gateway answers %i',
    async (status, body, code) => {
      gateway.reply(() => ({
        status,
        body,
        headers: status === 302 ? { location: `${gateway.url}/elsewhere` } : {},
      }));

      for (const mode of [fast, supervised]) {
        const response = await post(mode);
        expect(response.status).toBe(503);
        expect(await response.json()).toMatchObject({
          code,
          error: expect.stringContaining('unavailable right now'),
        });
      }
      // Neither retried nor followed.
      expect(new Set(gateway.requests.map((request) => request.path))).toEqual(
        new Set(['/v1/chat/completions'])
      );
      expect(documentText()).toContain('Ship in Q3.');
    }
  );

  it('says the model is busy when the gateway keeps limiting the rate', async () => {
    gateway.reply(() => ({
      status: 429,
      body: { error: { message: 'slow down' } },
      headers: { 'retry-after-ms': '1' },
    }));

    const response = await post(fast);

    expect(response.status).toBe(503);
    expect(await response.json()).toMatchObject({ code: 'ai_busy' });
    expect(gateway.requests).toHaveLength(3);
  });

  it('retries a passing server error', async () => {
    gateway.reply((request, index) =>
      index === 0
        ? {
            status: 500,
            body: { error: { message: 'oops' } },
            headers: { 'retry-after-ms': '1' },
          }
        : { tool: 'runCode', input: REPLACE_Q3(paragraphIn(request)) }
    );

    expect((await post(fast)).status).toBe(200);
    expect(gateway.requests).toHaveLength(2);
  });

  it('keeps 502 for an edit that failed for a reason of its own', async () => {
    gateway.reply(() => ({
      tool: 'runCode',
      input: { code: 'editor.noSuchMethod()', snippets: [] },
    }));

    const response = await post(fast);

    expect(response.status).toBe(502);
    expect(await response.json()).toEqual({
      error: expect.stringContaining('made no change'),
    });
  });
});

describe('buildModels', () => {
  const env = {
    ANTHROPIC_API_KEY: 'a',
    CEREBRAS_API_KEY: 'c',
    OPENAI_API_KEY: 'o',
    GOOGLE_GENERATIVE_AI_API_KEY: '',
    ROX_API_KEY: '',
    ROX_API_BASE: '',
    SYNC_WS_BASE: 'ws://sync.test',
    TRACE_ADMIN_KEY: '',
    INTERNAL_API_KEY: '',
  };
  const models = {
    fast: [{ provider: 'anthropic' as const, model: 'claude-test' }],
  };
  const chosen = (...args: Parameters<typeof buildModels>) =>
    (buildModels(...args).fast as { modelId: string }).modelId;

  it('uses the named models without the gateway key', () => {
    expect(chosen(env, models, 'fast')).toBe('claude-test');
    expect(() =>
      buildModels(
        env,
        { fast: [{ provider: 'google', model: 'gemini-test' }] },
        'fast'
      )
    ).toThrow('GOOGLE_GENERATIVE_AI_API_KEY is not set');
  });

  it('uses the gateway with its key, except for a caller that shows images', () => {
    const withKey = { ...env, ROX_API_KEY: 'test-key' };
    expect(chosen(withKey, models, 'fast')).toBe('rox-r1-max');
    expect(chosen(withKey, models, 'fast', { needsImages: true })).toBe(
      'claude-test'
    );
  });
});
