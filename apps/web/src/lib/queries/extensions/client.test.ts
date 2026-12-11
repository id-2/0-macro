import { err, ok } from 'neverthrow';
import { describe, expect, it } from 'vitest';
import {
  createExtensionsClient,
  type ExtensionRequest,
  type ExtensionTransport,
  errorFromResponse,
} from './client';

function recordingTransport(answer: Awaited<ReturnType<ExtensionTransport>>) {
  const sent: ExtensionRequest[] = [];
  const transport: ExtensionTransport = async (request) => {
    sent.push(request);
    return answer;
  };
  return { sent, transport };
}

describe('extensions client (P9 routes)', () => {
  it('sends the catalog query with the profile and skips empty fields', async () => {
    const { sent, transport } = recordingTransport(
      ok({ items: [], total: 0, shown: 0 })
    );
    const client = createExtensionsClient(transport);
    const page = await client.catalog({
      profileId: 'p 1',
      query: 'граф',
      category: '',
    });
    expect(page.isOk()).toBe(true);
    expect(sent[0]?.method).toBe('GET');
    expect(sent[0]?.path).toBe(
      '/catalog?profileId=p+1&query=%D0%B3%D1%80%D0%B0%D1%84'
    );
  });

  it('reads a package card under /catalog/{package}', async () => {
    const { sent, transport } = recordingTransport(ok({ item: {} }));
    await createExtensionsClient(transport).packageDetail(
      'rox.team-tasks',
      'p1'
    );
    expect(sent[0]?.path).toBe('/catalog/rox.team-tasks?profileId=p1');
  });

  it('plans under the profile, then consents and applies with plan id and digest', async () => {
    const { sent, transport } = recordingTransport(
      ok({ planId: 'plan/1', consentId: 'c1', application: 'applied' })
    );
    const client = createExtensionsClient(transport);
    await client.plan('p1', [{ kind: 'install', packageId: 'rox.team-tasks' }]);
    await client.consent('p1', 'plan/1', 'sha256:abc');
    await client.apply('install', 'p1', 'rox.team-tasks', {
      planId: 'plan/1',
      digest: 'sha256:abc',
    });
    expect(sent.map((r) => [r.method, r.path, r.body])).toEqual([
      [
        'POST',
        '/profiles/p1/plans',
        { changes: [{ kind: 'install', packageId: 'rox.team-tasks' }] },
      ],
      ['POST', '/profiles/p1/plans/plan%2F1/consent', { digest: 'sha256:abc' }],
      [
        'POST',
        '/profiles/p1/packages/rox.team-tasks/install',
        { planId: 'plan/1', digest: 'sha256:abc' },
      ],
    ]);
  });

  it('revokes under permissions/revoke with a caller operation id', async () => {
    const { sent, transport } = recordingTransport(
      ok({
        operationId: 'op-1',
        revoked: ['tasks.read'],
        stoppedLeases: 0,
        deactivatedParts: [],
      })
    );
    await createExtensionsClient(transport).revoke(
      'team-profile',
      'rox.agent-graph',
      {
        operationId: 'op-1',
        capabilities: ['tasks.read'],
      }
    );
    expect(sent[0]?.path).toBe(
      '/profiles/team-profile/packages/rox.agent-graph/permissions/revoke'
    );
    expect(sent[0]?.body).toEqual({
      operationId: 'op-1',
      capabilities: ['tasks.read'],
    });
  });

  it('reads diagnostics, permissions and audit of a profile', async () => {
    const { sent, transport } = recordingTransport(ok([]));
    const client = createExtensionsClient(transport);
    await client.diagnostics('p1', 'rox.team-tasks');
    await client.permissions('p1');
    await client.profiles();
    expect(sent.map((r) => r.path)).toEqual([
      '/profiles/p1/diagnostics?packageId=rox.team-tasks',
      '/profiles/p1/permissions',
      '/profiles',
    ]);
    const audit = recordingTransport(ok({ entries: [], nextCursor: null }));
    await createExtensionsClient(audit.transport).audit('p1', { limit: 50 });
    expect(audit.sent[0]?.path).toBe('/profiles/p1/audit?limit=50');
    const eff = recordingTransport(
      ok({
        identity: { userId: 'u1', teamId: null, profileId: 'p1' },
        packages: [],
      })
    );
    const effRes = await createExtensionsClient(eff.transport).effective();
    expect(effRes.isOk()).toBe(true);
    expect(eff.sent[0]?.path).toBe('/effective');
  });

  it('passes the service code through', async () => {
    const { transport } = recordingTransport(
      err({ code: 'consent_missing', status: 409 })
    );
    const result = await createExtensionsClient(transport).apply(
      'install',
      'p',
      'x',
      {
        planId: 'a',
        digest: 'd',
      }
    );
    expect(result._unsafeUnwrapErr()).toEqual({
      code: 'consent_missing',
      status: 409,
    });
  });

  it('rejects a body without the field the caller depends on', async () => {
    const { transport } = recordingTransport(ok({ unexpected: true }));
    const client = createExtensionsClient(transport);
    expect((await client.plan('p', []))._unsafeUnwrapErr().code).toBe(
      'invalid_response'
    );
    expect((await client.profiles())._unsafeUnwrapErr().code).toBe(
      'invalid_response'
    );
    const flatEff = recordingTransport(ok({ profileId: 'p1', packages: [] }));
    expect(
      (
        await createExtensionsClient(flatEff.transport).effective()
      )._unsafeUnwrapErr().code
    ).toBe('invalid_response');
  });
});

describe('errorFromResponse', () => {
  it('reads the snake_case code of an error body', async () => {
    const response = new Response(JSON.stringify({ code: 'plan_stale' }), {
      status: 409,
    });
    expect(await errorFromResponse(response)).toEqual({
      code: 'plan_stale',
      status: 409,
    });
  });

  it('keeps the code of a service 503 and treats a bare gateway answer as unreachable', async () => {
    const service = new Response(
      JSON.stringify({ code: 'catalog_untrusted' }),
      { status: 503 }
    );
    expect((await errorFromResponse(service)).code).toBe('catalog_untrusted');
    expect(
      (await errorFromResponse(new Response('', { status: 503 }))).code
    ).toBe('unreachable');
  });

  it('ignores a code that is not snake_case', async () => {
    const response = new Response(JSON.stringify({ code: '<b>x</b>' }), {
      status: 400,
    });
    expect((await errorFromResponse(response)).code).not.toBe('<b>x</b>');
  });
});
