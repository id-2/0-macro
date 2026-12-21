import { expect, test } from 'bun:test';
import { Rox, RoxRateLimitedError } from '../../macro';

const runId = '5d20cd76-a521-4358-8ce3-9076b4b9d227';

test('onboarding reads status and sends imports to the owning services', async () => {
  const calls: Array<{
    path: string;
    method: string;
    auth: string | null;
    body: unknown;
  }> = [];
  const server = Bun.serve({
    hostname: '127.0.0.1',
    port: 0,
    async fetch(request) {
      const path = new URL(request.url).pathname;
      calls.push({
        path,
        method: request.method,
        auth: request.headers.get('authorization'),
        body: request.method === 'GET' ? null : await request.json(),
      });
      if (path === '/cognition/onboarding/agent') {
        return Response.json({ mcpUrl: null, connection: null, run: null });
      }
      return Response.json(
        { code: 'rate_limited', message: 'Try again shortly' },
        {
          status: 429,
          headers: { 'Retry-After': '12' },
        },
      );
    },
  });
  try {
    const rox = new Rox({
      token: 'synthetic-bearer',
      hosts: {
        cognition: new URL('/cognition', server.url).href,
        'agent-harness': new URL('/agent-harness', server.url).href,
      },
    });
    expect(await rox.onboarding.status()).toEqual({
      mcpUrl: null,
      connection: null,
      run: null,
    });

    for (const send of [
      () => rox.memory.import(runId, ['Prefers metric units']),
      () => rox.agentSessions.import(runId, []),
    ]) {
      await expect(send()).rejects.toMatchObject({
        name: RoxRateLimitedError.name,
        status: 429,
        retryAfterSeconds: 12,
      });
    }
    expect(calls).toEqual([
      {
        path: '/cognition/onboarding/agent',
        method: 'GET',
        auth: 'Bearer synthetic-bearer',
        body: null,
      },
      {
        path: '/cognition/memory/import',
        method: 'POST',
        auth: 'Bearer synthetic-bearer',
        body: { runId, lines: ['Prefers metric units'] },
      },
      {
        path: '/agent-harness/agent-sessions/import',
        method: 'POST',
        auth: 'Bearer synthetic-bearer',
        body: { runId, sessions: [] },
      },
    ]);
  } finally {
    await server.stop(true);
  }
});
