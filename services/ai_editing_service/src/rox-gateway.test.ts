import { generateText, streamText, tool } from 'ai';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { z } from 'zod';
import { fakeGateway } from './gateway-test-fixtures';
import { modelFailure } from './model-failure';
import { roxGatewayModel } from './rox-gateway';

let gateway: Awaited<ReturnType<typeof fakeGateway>>;
beforeAll(async () => {
  gateway = await fakeGateway();
});
afterAll(() => gateway.close());

const model = (options?: Parameters<typeof roxGatewayModel>[1]) =>
  roxGatewayModel(
    { ROX_API_KEY: 'test-key', ROX_API_BASE: gateway.url },
    options
  )!;
const failure = (run: () => Promise<unknown>) =>
  run().then(
    () => undefined,
    (error: unknown) => modelFailure(error)?.code
  );
const ping = {
  prompt: 'hi',
  tools: { ping: tool({ inputSchema: z.object({}) }) },
  toolChoice: 'required' as const,
};

/** Read a stream the way the supervisor does. */
async function readStream(options: Parameters<typeof roxGatewayModel>[1]) {
  const result = streamText({
    model: model(options),
    prompt: 'hi',
    onError: () => {},
  });
  for await (const part of result.fullStream) {
    if (part.type === 'error') throw part.error;
    if (part.type === 'abort') throw new Error('edit session aborted');
  }
}

describe('roxGatewayModel', () => {
  it('is off without a key', () => {
    for (const ROX_API_KEY of ['', '  '])
      expect(
        roxGatewayModel({ ROX_API_KEY, ROX_API_BASE: '' })
      ).toBeUndefined();
  });

  it('reports a call that never answers as a timeout', async () => {
    gateway.reply(() => ({ hang: true }));
    const options = { callTimeoutMs: 50 };

    expect(
      await failure(() => generateText({ model: model(options), prompt: 'hi' }))
    ).toBe('ai_timeout');
    expect(await failure(() => readStream(options))).toBe('ai_timeout');
  });

  it('reports a stream that goes quiet as a timeout', async () => {
    gateway.reply(() => ({ hang: true, afterText: 'Let me' }));

    expect(await failure(() => readStream({ callTimeoutMs: 100 }))).toBe(
      'ai_timeout'
    );
  });

  it('shares one time budget between its calls', async () => {
    const slow = model({ budgetMs: 200 });
    gateway.reply(() => ({ text: 'ok' }));
    await generateText({ model: slow, prompt: 'hi' });
    await new Promise((resolve) => setTimeout(resolve, 250));

    expect(
      await failure(() => generateText({ model: slow, prompt: 'hi' }))
    ).toBe('ai_timeout');
  });

  it('asks again without forcing a tool when the model refuses to be forced', async () => {
    gateway.reply(({ body }) =>
      body.tool_choice === 'required'
        ? {
            status: 400,
            body: {
              error: { message: 'tool_choice "required" is not supported' },
            },
          }
        : { tool: 'ping', input: {} }
    );

    const { toolCalls } = await generateText({ model: model(), ...ping });

    expect(toolCalls).toMatchObject([{ toolName: 'ping' }]);
    expect(gateway.requests.map(({ body }) => body.tool_choice)).toEqual([
      'required',
      'auto',
    ]);
  });

  it('does not repeat a request refused for another reason', async () => {
    gateway.reply(() => ({
      status: 400,
      body: { error: { message: 'context length exceeded' } },
    }));

    // This request is at fault, not the model.
    expect(
      await failure(() => generateText({ model: model(), ...ping }))
    ).toBeUndefined();
    expect(gateway.requests).toHaveLength(1);
  });

  it('reports a host that cannot be reached as unavailable', async () => {
    const unreachable = roxGatewayModel({
      ROX_API_KEY: 'test-key',
      ROX_API_BASE: 'http://127.0.0.1:1/v1',
    })!;
    expect(
      await failure(() =>
        generateText({ model: unreachable, prompt: 'hi', maxRetries: 0 })
      )
    ).toBe('ai_unavailable');
  });
});
