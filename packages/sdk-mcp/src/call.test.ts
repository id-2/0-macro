import { afterEach, describe, expect, expectTypeOf, test, vi } from 'vitest';
import type { BookingLinkDraft } from '../../sdk/generated/calendar/types.gen';
import type { Document } from '../../sdk/src/entities/documents/document';
import { Macro } from '../../sdk/src/macro';
import { generateAdapters, planRequest } from '../scripts/openapi';
import { policyReport } from '../scripts/policy';
import { runOperation } from './call';
import type { Operation } from './catalog';
import { catalog, handleClasses } from './generated/catalog';
import {
  assessPolicy,
  type PolicyAssessment,
  type PolicyControl,
} from './policy';
import { buildTools } from './tools';
import { InputValidators } from './validate';

const validators = new InputValidators(catalog);

function operation(name: string) {
  const found = catalog.operations.find((candidate) => candidate.name === name);
  if (!found) throw new Error(`no operation ${name}`);
  return found;
}

type Recorded = { method: string; url: string; body: string | undefined };

/** A Macro client whose requests answer from `respond`, recording each. */
function macroAnswering(
  respond: (request: Recorded, authorization: string | null) => Response
) {
  const requests: Recorded[] = [];
  vi.stubGlobal(
    'fetch',
    async (input: Request | string, init?: RequestInit) => {
      const request = new Request(input, init);
      const body = request.body ? await request.text() : undefined;
      const recorded = { method: request.method, url: request.url, body };
      requests.push(recorded);
      return respond(recorded, request.headers.get('authorization'));
    }
  );
  const macro = new Macro({
    token: 'test-token',
    env: 'dev',
    hosts: {
      storage: 'https://storage.test',
      calendar: 'https://calendar.test',
    },
    webAppUrl: 'https://app.test',
  });
  return { macro, requests };
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('Document.content consumer contract', () => {
  const id = '0192f4c8-doc';
  const operationName = 'Document.content';
  const textURL = `https://storage.test/documents/${id}/text-content`;
  const exportURL = `https://storage.test/documents/${id}/export`;
  const fileURL = 'https://object-store.test/content?signature=synthetic';
  const assessment = {
    decision: 'confirm',
    reason: 'conditional',
    effects: ['document.read', 'document.download'],
  } satisfies PolicyAssessment;

  function consumer(respond: Parameters<typeof macroAnswering>[0]) {
    const { macro, requests } = macroAnswering(respond);
    const operationOptions = {
      operation: operation(operationName),
      macro,
      catalog,
      classes: handleClasses,
      validators,
    };
    return { macro, requests, operationOptions };
  }

  test.each(['# Notes', ''])(
    'reads the SDK text as-is without exporting (%j)',
    async (text) => {
      expectTypeOf<Document['content']>().toEqualTypeOf<
        () => Promise<string>
      >();
      const { macro, requests } = consumer(() => Response.json({ text }));
      const result: string = await macro.documents.byId(id).content();
      expect(result).toBe(text);
      expect(requests).toEqual([
        { method: 'GET', url: textURL, body: undefined },
      ]);
    }
  );

  test('allows the null-text export and signed download only after confirmation', async () => {
    const authorizations: (string | null)[] = [];
    const { operationOptions, requests } = consumer(
      ({ url }, authorization) => {
        authorizations.push(authorization);
        if (url === textURL) return Response.json({ text: null });
        if (url === exportURL) {
          return Response.json({ presigned_url: fileURL });
        }
        if (url === fileURL)
          return new Response('synthetic downloaded content');
        throw new Error(`Unexpected URL: ${url}`);
      }
    );
    const started = Promise.withResolvers<void>();
    const approval = Promise.withResolvers<boolean>();
    const confirm = vi.fn(() => {
      started.resolve();
      return approval.promise;
    });
    const pending = runOperation({
      ...operationOptions,
      input: { document: id },
      policy: { mode: 'enforce', operations: [operationName], confirm },
    });
    await Promise.race([
      started.promise,
      pending.then(() => {
        throw new Error('Operation finished before asking for confirmation');
      }),
    ]);
    expect(confirm).toHaveBeenCalledExactlyOnceWith(assessment);
    expect(requests).toEqual([]);
    approval.resolve(true);
    const result = await pending;
    expect(result.isError).toBeUndefined();
    expect(result.structuredContent).toEqual({
      result: 'synthetic downloaded content',
      url: `https://app.test/app/md/${id}`,
    });
    expect(requests).toEqual(
      [textURL, exportURL, fileURL].map((url) => ({
        method: 'GET',
        url,
        body: undefined,
      }))
    );
    expect(authorizations).toEqual([
      'Bearer test-token',
      'Bearer test-token',
      null,
    ]);
  });

  test('rejects malformed input before consulting the policy or issuing requests', async () => {
    const { operationOptions, requests } = consumer(() => Response.json({}));
    const observePolicy = vi.fn();
    const result = await runOperation({
      ...operationOptions,
      input: { document: 123 },
      observePolicy,
    });
    expect(result.structuredContent).toMatchObject({
      error: { code: 'invalid' },
    });
    expect(observePolicy).not.toHaveBeenCalled();
    expect(requests).toEqual([]);
  });

  test('denies a read-only profile and a declined confirmation without any requests', async () => {
    const { operationOptions, requests } = consumer(() => Response.json({}));
    const confirm = vi.fn(async () => false);
    const policy: PolicyControl = {
      mode: 'enforce',
      operations: [operationName],
      confirm,
    };
    const options = { ...operationOptions, input: { document: id } };

    const readOnly = await runOperation({
      ...options,
      policy: { ...policy, effects: ['document.read'] },
    });
    expect(readOnly.structuredContent).toMatchObject({
      error: { code: 'forbidden' },
    });
    expect(confirm).not.toHaveBeenCalled();

    const declined = await runOperation({ ...options, policy });
    expect(declined.structuredContent).toMatchObject({
      error: { code: 'forbidden' },
    });
    expect(confirm).toHaveBeenCalledExactlyOnceWith(assessment);
    expect(requests).toEqual([]);
  });
});

describe('runOperation', () => {
  test('CRM rule activation resolves entity references and preserves the observed token', async () => {
    const token = { kind: 'legacy', fingerprint: 'observed-state' };
    const { macro, requests } = macroAnswering(() =>
      Response.json({
        audit_event_id: 'event-1',
        effect: 'Whole-thread sharing.',
        enabled: true,
        mode: 'selected',
        replayed: false,
        revision: 1,
        token,
      })
    );
    const result = await runOperation({
      operation: operation('crm.emailPrivacy.replaceRules'),
      input: {
        rules: {
          schemaVersion: 1,
          include: [
            { kind: 'contact', contact: 'contact-1' },
            { kind: 'company', company: 'company-1' },
            { kind: 'thread', thread: 'thread-1' },
          ],
        },
        options: {
          ifPolicy: token,
          idempotencyKey: '00000000-0000-4000-8000-000000000001',
        },
      },
      macro,
      catalog,
      classes: handleClasses,
      validators,
    });
    expect(result.isError).toBeUndefined();
    expect(requests).toHaveLength(1);
    expect(requests[0]?.method).toBe('PUT');
    expect(new URL(requests[0]?.url ?? '').pathname).toBe(
      '/crm/email-privacy/policy'
    );
    expect(JSON.parse(requests[0]?.body ?? '')).toEqual({
      change: {
        action: 'replace_rules',
        rules: {
          schema_version: 1,
          include: [
            { kind: 'contact', contact_id: 'contact-1' },
            { kind: 'company', company_id: 'company-1' },
            { kind: 'thread', thread_id: 'thread-1' },
          ],
        },
      },
      if_policy: token,
      request_id: '00000000-0000-4000-8000-000000000001',
    });
  });

  test('CRM preview replacement resolves the exact previously observed handle', async () => {
    const token = { kind: 'legacy', fingerprint: 'observed-state' };
    const { macro, requests } = macroAnswering(() =>
      Response.json({
        preview_id: 'new-preview',
        context_id: 'context',
        counts: {},
        created_at: '2026-01-01T00:00:00Z',
        expires_at: '2026-01-01T00:05:00Z',
        scanned_threads: 0,
        status: 'pending',
      })
    );
    const result = await runOperation({
      operation: operation('crm.emailPrivacy.previewRules'),
      input: {
        rules: { schemaVersion: 1, include: [] },
        options: { ifPolicy: token, ifPreview: 'previous-preview' },
      },
      macro,
      catalog,
      classes: handleClasses,
      validators,
    });
    expect(result.isError).toBeUndefined();
    expect(requests).toHaveLength(1);
    expect(JSON.parse(requests[0]?.body ?? '')).toMatchObject({
      if_policy: token,
      if_preview_id: 'previous-preview',
    });
  });

  test.each([
    'initiative-1',
    'https://rox.one/app/initiative/initiative-1',
    'https://rox.one/app/projects/initiative-1/overview/?tab=tasks',
  ])('task creation accepts initiative reference %s', async (initiative) => {
    const { macro, requests } = macroAnswering(() =>
      Response.json({ documentId: 'task-1' })
    );

    const result = await runOperation({
      operation: operation('tasks.create'),
      input: { opts: { name: 'Follow up', initiative, assignees: [] } },
      macro,
      catalog,
      classes: handleClasses,
      validators,
    });

    expect(result.isError).toBeUndefined();
    expect(requests).toHaveLength(1);
    expect(JSON.parse(requests[0]?.body ?? '')).toMatchObject({
      propertyValues: expect.arrayContaining([
        expect.objectContaining({
          value: {
            type: 'entity_reference',
            reference: { entity_id: 'initiative-1', entity_type: 'INITIATIVE' },
          },
        }),
      ]),
    });
  });

  test('a failed URL reload preserves a successful booking link edit', async () => {
    const draft: BookingLinkDraft = {
      event: {
        title: 'Intro',
        slug: 'intro',
        description: '',
        durationMinutes: 30,
        location: '',
        googleMeet: false,
        enabled: true,
        mode: 'individual',
        hosts: ['macro|owner@example.com'],
        beforeMinutes: 0,
        afterMinutes: 0,
        noticeMinutes: 60,
        horizonDays: 30,
        intervalMinutes: 30,
        requiresConfirmation: false,
        questions: [],
      },
      schedule: {
        name: 'Working hours',
        timeZone: 'UTC',
        weekly: [],
        overrides: [],
      },
    };
    const saved = {
      profileId: 'profile-1',
      eventTypeId: 'link-1',
      revision: 4,
      draft,
    };
    let reads = 0;
    const { macro, requests } = macroAnswering((request) => {
      if (request.method === 'PUT') return Response.json(saved);
      reads++;
      if (reads === 1)
        return Response.json({ links: [{ ...saved, revision: 3 }] });
      return Response.json({ message: 'link unavailable' }, { status: 404 });
    });

    const result = await runOperation({
      operation: operation('BookingLink.edit'),
      input: {
        bookingLink: { id: 'link-1' },
        draft,
        options: { userConfirmation: 'Yes, save it.' },
      },
      macro,
      catalog,
      classes: handleClasses,
      validators,
    });

    expect(requests.map((request) => request.method)).toEqual([
      'GET',
      'PUT',
      'GET',
    ]);
    expect(result.isError).toBeUndefined();
    expect(result.structuredContent).toEqual({
      result: {
        id: 'link-1',
        detail: saved,
        url: 'https://app.test/app/book/profile-1/intro',
      },
    });

    const failedRead = await runOperation({
      operation: operation('BookingLink.webUrl'),
      input: { bookingLink: { id: 'link-1' } },
      macro,
      catalog,
      classes: handleClasses,
      validators,
    });
    expect(failedRead.isError).toBe(true);
    expect(failedRead.structuredContent).toMatchObject({
      error: { code: 'not_found' },
    });
  });

  test('a Macro URL addresses the handle its last path segment names', async () => {
    const { macro, requests } = macroAnswering(() =>
      Response.json({ permission: 'edit' })
    );

    const result = await runOperation({
      operation: operation('Document.permission'),
      input: { document: 'https://rox.one/app/md/0192f4c8-doc' },
      macro,
      catalog,
      classes: handleClasses,
      validators,
    });

    expect(result.isError).toBeUndefined();
    expect(requests).toEqual([
      {
        method: 'GET',
        url: 'https://storage.test/entity/document/0192f4c8-doc/permissions',
        body: undefined,
      },
    ]);
    expect(result.structuredContent).toEqual({
      result: { permission: 'edit' },
      url: 'https://app.test/app/md/0192f4c8-doc',
    });
  });

  test('an input the schema rejects never reaches the API', async () => {
    const { macro, requests } = macroAnswering(() => Response.json({}));

    const result = await runOperation({
      operation: operation('Document.permission'),
      input: { document: 'doc-1', surprise: true },
      macro,
      catalog,
      classes: handleClasses,
      validators,
    });

    expect(requests).toEqual([]);
    expect(result.isError).toBe(true);
    expect(result.structuredContent).toEqual({
      error: {
        code: 'invalid',
        message: 'input: Unrecognized key: "surprise"',
      },
    });
  });

  test('a 404 is not_found and a 500 hides the server body', async () => {
    const notFound = macroAnswering(() =>
      Response.json({ message: 'document is gone' }, { status: 404 })
    );
    const missing = await runOperation({
      operation: operation('Document.permission'),
      input: { document: 'doc-1' },
      macro: notFound.macro,
      catalog,
      classes: handleClasses,
      validators,
    });
    expect(missing.structuredContent).toEqual({
      error: {
        code: 'not_found',
        message: 'Macro API error 404: document is gone',
      },
    });

    const failing = macroAnswering(() =>
      Response.json({ message: 'pool exhausted at db-3' }, { status: 500 })
    );
    const failed = await runOperation({
      operation: operation('Document.permission'),
      input: { document: 'doc-1' },
      macro: failing.macro,
      catalog,
      classes: handleClasses,
      validators,
    });
    expect(failed.structuredContent).toEqual({
      error: { code: 'internal', message: 'Macro API error 500' },
    });
  });

  test('published iterable input limits agree with runtime validation', () => {
    const list = operation('channels.list');
    const limit = {
      type: 'integer',
      minimum: 1,
      maximum: 200,
      description: 'Most items to return (default 50).',
    };
    const method = buildTools(catalog, 'method').find((tool) =>
      tool.operations.has(list.name)
    );
    expect(method?.inputSchema).toMatchObject({
      properties: { maxItems: limit },
    });
    const entity = buildTools(catalog, 'entity').find((tool) =>
      tool.operations.has(list.name)
    );
    expect(entity?.inputSchema).toMatchObject({
      oneOf: expect.arrayContaining([
        expect.objectContaining({
          properties: expect.objectContaining({
            op: { const: list.name },
            maxItems: limit,
          }),
        }),
      ]),
    });

    const validate = validators.operation(list);
    expect(validate.safeParse({}).success).toBe(true);
    for (const maxItems of [1, 200]) {
      expect(validate.safeParse({ maxItems }).success).toBe(true);
    }
    for (const maxItems of [0, 201, 1.5, '2', null]) {
      expect(validate.safeParse({ maxItems }).success).toBe(false);
    }
    const nonIterable = validators.operation(operation('Document.permission'));
    expect(
      nonIterable.safeParse({ document: 'doc-1', maxItems: 2 }).success
    ).toBe(false);
  });

  test('receiver, required parameters and rest arrays share the input contract', () => {
    const sample: Operation = {
      ...operation('Document.permission'),
      name: 'Document.sample',
      parameters: [
        {
          name: 'label',
          schema: { type: 'string' },
          optional: false,
          rest: false,
        },
        {
          name: 'items',
          schema: { type: 'string' },
          optional: true,
          rest: true,
        },
      ],
    };
    const sampleCatalog = { ...catalog, operations: [sample] };
    const [tool] = buildTools(sampleCatalog, 'method');
    expect(tool?.inputSchema).toMatchObject({
      properties: {
        document: { type: 'string' },
        label: { type: 'string' },
        items: { type: 'array', items: { type: 'string' } },
      },
      required: ['document', 'label'],
      additionalProperties: false,
    });
    const validate = new InputValidators(sampleCatalog).operation(sample);
    const input = { document: 'doc-1', label: 'label' };
    expect(validate.safeParse(input).success).toBe(true);
    expect(validate.safeParse({ ...input, items: ['a'] }).success).toBe(true);
    expect(validate.safeParse({ ...input, items: 'a' }).success).toBe(false);
    expect(validate.safeParse({ ...input, items: [1] }).success).toBe(false);
    expect(validate.safeParse({ document: 'doc-1' }).success).toBe(false);
    expect(validate.safeParse({ label: 'label' }).success).toBe(false);
  });

  test('an iterating operation stops at maxItems without fetching further pages', async () => {
    const { macro, requests } = macroAnswering(() =>
      Response.json({
        items: [
          { id: 'channel-1', name: 'General', channel_type: 'public' },
          { id: 'channel-2', name: 'Random', channel_type: 'public' },
          { id: 'channel-3', name: 'Design', channel_type: 'public' },
        ],
        next_cursor: 'cursor-2',
      })
    );

    const result = await runOperation({
      operation: operation('channels.list'),
      input: { maxItems: 2 },
      macro,
      catalog,
      classes: handleClasses,
      validators,
    });

    expect(requests).toHaveLength(1);
    expect(result.content).toEqual([
      { type: 'text', text: 'channels.list: 2 items' },
    ]);
    expect(result.structuredContent).toEqual({
      result: [
        { id: 'channel-1', url: 'https://app.test/app/channel/channel-1' },
        { id: 'channel-2', url: 'https://app.test/app/channel/channel-2' },
      ],
    });
  });

  test('an abstract handle parameter takes any subclass by kind and id', async () => {
    const { macro, requests } = macroAnswering(() =>
      Response.json({ entityId: 'project-1', entityType: 'project' })
    );

    const result = await runOperation({
      operation: operation('favorites.add'),
      input: { entity: { kind: 'Project', id: 'project-1' } },
      macro,
      catalog,
      classes: handleClasses,
      validators,
    });

    expect(result.isError).toBeUndefined();
    expect(
      requests.map((request) => [
        request.method,
        JSON.parse(request.body ?? ''),
      ])
    ).toEqual([['POST', { entityId: 'project-1', entityType: 'project' }]]);
  });
});

describe('shadow policy', () => {
  test('a throwing observer cannot prevent or repeat a reversible delete', async () => {
    const { macro, requests } = macroAnswering(() => Response.json({}));
    const observations: PolicyAssessment[] = [];
    const result = await runOperation({
      operation: operation('Document.delete'),
      input: { document: 'doc-1' },
      macro,
      catalog,
      classes: handleClasses,
      validators,
      observePolicy(assessment) {
        observations.push(assessment);
        throw new Error('observer unavailable');
      },
    });
    expect(result.isError).toBeUndefined();
    expect(requests.map((request) => request.url)).toEqual([
      'https://storage.test/documents/doc-1',
    ]);
    expect(observations).toEqual([
      { decision: 'allow', reason: 'mapped', effects: ['document.trash'] },
    ]);
  });

  test('only effect labels leave a validated access operation, even if the recorder rejects', async () => {
    const { macro, requests } = macroAnswering(() => Response.json({}));
    const observations: PolicyAssessment[] = [];
    for (const accessLevel of ['view', undefined, 'owner']) {
      const result = await runOperation({
        operation: operation('Document.access.grant'),
        input: { document: 'doc-1', user: 'user-1', accessLevel },
        macro,
        catalog,
        classes: handleClasses,
        validators,
        async observePolicy(assessment) {
          observations.push(assessment);
          throw new Error('recording failed');
        },
      });
      expect(result.isError).toBeUndefined();
    }
    expect(requests).toHaveLength(3);
    expect(observations).toEqual([
      { decision: 'confirm', reason: 'mapped', effects: ['access.setDirect'] },
      {
        decision: 'confirm',
        reason: 'mapped',
        effects: ['access.revokeDirect'],
      },
      { decision: 'deny', reason: 'unsupported', effects: [] },
    ]);
  });

  test('estimates the strictest possible action before a response and preserves its conditions', () => {
    const deletion = operation('Document.delete');
    expect(assessPolicy(deletion).decision).toBe('confirm');
    expect(assessPolicy(deletion, {}).decision).toBe('allow');
    expect(
      assessPolicy(deletion, { opts: { permanent: true } }).effects
    ).toEqual(['document.purge']);
    expect(() => assessPolicy(deletion, { permanent: true })).toThrow();
    expect(assessPolicy({ ...deletion, shadowEffects: null }, {})).toEqual({
      decision: 'deny',
      reason: 'stale',
      effects: [],
    });
  });
});

describe('host effect policy', () => {
  const deletion = operation('Document.delete');
  const purge = { document: 'doc-1', opts: { permanent: true } };
  const enforce: PolicyControl = {
    mode: 'enforce',
    operations: [deletion.name],
  };

  function client() {
    const { macro, requests } = macroAnswering(() => Response.json({}));
    return {
      requests,
      options: {
        macro,
        catalog,
        classes: handleClasses,
        validators,
        operation: deletion,
        input: purge,
      },
    };
  }

  test('shadow reports a profile denial without prompting or blocking', async () => {
    const { options, requests } = client();
    const confirm = vi.fn(async () => false);
    const observePolicy = vi.fn();
    const result = await runOperation({
      ...options,
      policy: { mode: 'shadow', operations: [], confirm },
      observePolicy,
    });
    expect(observePolicy).toHaveBeenCalledWith({
      decision: 'deny',
      reason: 'profile',
      effects: [],
    });
    expect(confirm).not.toHaveBeenCalled();
    expect(result.isError).toBeUndefined();
    expect(requests).toHaveLength(1);
  });

  test('an empty profile denies a mapped action and input cannot supply grants', async () => {
    const { options, requests } = client();
    const observePolicy = vi.fn();
    const restricted = {
      ...options,
      policy: { ...enforce, operations: [] },
      observePolicy,
    };
    const input = { document: 'doc-1' };
    const invalid = await runOperation({
      ...restricted,
      input: { ...input, policy: enforce },
    });
    expect(invalid.structuredContent).toMatchObject({
      error: { code: 'invalid' },
    });
    expect(observePolicy).not.toHaveBeenCalled();
    const denied = await runOperation({ ...restricted, input });
    expect(denied.structuredContent).toMatchObject({
      error: { code: 'forbidden' },
    });
    expect(observePolicy).toHaveBeenCalledExactlyOnceWith({
      decision: 'deny',
      reason: 'profile',
      effects: [],
    });
    expect(requests).toEqual([]);
  });

  test('an effect allowlist permits trash but refuses purge before confirmation', async () => {
    const { options, requests } = client();
    const confirm = vi.fn(async () => true);
    const policy = { ...enforce, effects: ['document.trash'], confirm };
    const trash = await runOperation({
      ...options,
      input: { document: 'doc-1' },
      policy,
    });
    expect(trash.isError).toBeUndefined();
    const result = await runOperation({
      ...options,
      policy,
      observePolicy(assessment) {
        assessment.decision = 'allow';
      },
    });
    expect(result.structuredContent).toMatchObject({
      error: { code: 'forbidden' },
    });
    expect(confirm).not.toHaveBeenCalled();
    expect(requests.map((request) => request.url)).toEqual([
      'https://storage.test/documents/doc-1',
    ]);
  });

  test('a confirmation sees the original decision and no input, even after observer mutation', async () => {
    const { options, requests } = client();
    const confirm = vi.fn(async () => true);
    const result = await runOperation({
      ...options,
      policy: { ...enforce, confirm },
      observePolicy(assessment) {
        assessment.decision = 'allow';
        Reflect.set(assessment.effects, 0, 'document.trash');
      },
    });
    expect(confirm).toHaveBeenCalledExactlyOnceWith({
      decision: 'confirm',
      reason: 'mapped',
      effects: ['document.purge'],
    });
    expect(result.isError).toBeUndefined();
    expect(requests.map((request) => request.url)).toEqual([
      'https://storage.test/documents/doc-1/permanent',
    ]);
  });

  test.each([
    { outcome: 'missing', confirm: undefined },
    { outcome: 'declined', confirm: async () => false },
    {
      outcome: 'failed',
      confirm: async () => {
        throw new Error('private confirmation details');
      },
    },
  ])('a $outcome confirmation prevents the request', async ({ confirm }) => {
    const { options, requests } = client();
    const result = await runOperation({
      ...options,
      policy: { ...enforce, confirm },
    });
    expect(result.structuredContent).toMatchObject({
      error: { code: 'forbidden' },
    });
    expect(JSON.stringify(result)).not.toContain(
      'private confirmation details'
    );
    expect(requests).toEqual([]);
  });

  test('neither proposals nor stale reviews can be confirmed into grants', async () => {
    const { options, requests } = client();
    const confirm = vi.fn(async () => true);
    const observePolicy = vi.fn();
    const favorite = operation('Document.favorite');
    for (const candidate of [favorite, { ...deletion, shadowEffects: null }]) {
      const result = await runOperation({
        ...options,
        operation: candidate,
        input: { document: 'doc-1' },
        policy: { ...enforce, operations: [candidate.name], confirm },
        observePolicy,
      });
      expect(result.structuredContent).toMatchObject({
        error: { code: 'forbidden' },
      });
    }
    expect(observePolicy.mock.calls).toEqual([
      [{ decision: 'deny', reason: 'unmapped', effects: [] }],
      [{ decision: 'deny', reason: 'stale', effects: [] }],
    ]);
    expect(confirm).not.toHaveBeenCalled();
    expect(requests).toEqual([]);
  });
});

describe('reviewed SDK reads', () => {
  test('sensitive reads require confirmation on every reviewed entry point', () => {
    for (const name of [
      'AgentSession.queue',
      'Company.contacts',
      'Contact.readPhones',
      'Database.rowHistory',
      'DatabaseRow.history',
      'EmailThread.calendarInvitations',
      'EmailThread.readReceipts',
      'ExternalChat.messageAttachments',
      'Link.settingsOperations',
      'Routine.history',
      'Routine.runCosts',
      'crm.emailPrivacy.settings',
      'meetings.active',
    ]) {
      expect(assessPolicy(operation(name)), name).toMatchObject({
        decision: 'confirm',
        reason: 'mapped',
      });
    }
    expect(assessPolicy(operation('DatabaseRow.history')).effects).toEqual(
      assessPolicy(operation('Database.rowHistory')).effects
    );
    expect(assessPolicy(operation('Document.shortId'))).toMatchObject({
      decision: 'allow',
      reason: 'mapped',
      effects: ['document.read'],
    });
  });

  test.each([
    ['Channel.myAccessRequest', 'access.readRequests', 'allow'],
    ['Form.sharePermissions', 'access.readSharing', 'allow'],
    ['bots.me', 'agent.list', 'allow'],
    ['agents.coding', 'agent.readSettings', 'allow'],
    ['calendar.booking.settings', 'calendar.readBookingSettings', 'allow'],
    ['calls.active', 'call.readActive', 'allow'],
    ['meetings.list', 'call.readMeetingLinks', 'confirm'],
    ['channels.labels.list', 'channel.readLabels', 'allow'],
    ['crm.emailPrivacy.get', 'crm.readEmailPrivacy', 'confirm'],
    ['crm.stages', 'crm.readSettings', 'allow'],
    ['databases.list', 'database.list', 'allow'],
    ['email.filters', 'email.readFilters', 'confirm'],
    ['EmailMessage.operationStatus', 'email.readOperationStatus', 'allow'],
    ['email.labels', 'email.readSettings', 'allow'],
    ['harnesses.list', 'harness.list', 'allow'],
    ['initiatives.summaries', 'initiative.list', 'allow'],
    ['notifications.preferences', 'notification.readSettings', 'allow'],
    ['agents.dailyLimit', 'routine.readLimits', 'allow'],
    ['Routine.template', 'routine.readTemplate', 'allow'],
    ['agentSessions.codingPreferences', 'session.readPreferences', 'allow'],
    ['Team.members', 'team.read', 'allow'],
    ['time.timer', 'time.readTimer', 'allow'],
    ['users.me', 'user.readSelf', 'allow'],
  ])('%s is a reviewed %s read that resolves to %s', (name, kind, decision) => {
    expect(assessPolicy(operation(name))).toEqual({
      decision,
      reason: 'mapped',
      effects: [kind],
    });
  });

  test('reads that initialize server state stay unmapped', () => {
    for (const name of [
      'calendar.booking.links',
      'crm.pipelines.list',
      'crm.pipelines.listWithFields',
    ])
      expect(assessPolicy(operation(name)), name).toEqual({
        decision: 'deny',
        reason: 'unmapped',
        effects: [],
      });
  });

  test('a meeting list grant alone does not disclose invitation tokens', async () => {
    const { macro, requests } = macroAnswering(() =>
      Response.json({ meetings: [] })
    );
    const op = operation('meetings.list');
    const result = await runOperation({
      macro,
      catalog,
      classes: handleClasses,
      validators,
      operation: op,
      input: {},
      policy: { mode: 'enforce', operations: [op.name] },
    });
    expect(result.structuredContent).toMatchObject({
      error: { code: 'forbidden' },
    });
    expect(requests).toEqual([]);
  });

  test('the summary counts every branch without naming operations', () => {
    const operations = [
      operation('Document.shortId'),
      operation('Contact.readPhones'),
      operation('Document.content'),
      { ...operation('Document.delete'), shadowEffects: null },
      operation('Document.favorite'),
    ];
    const report = policyReport(operations, ['--summary']);
    expect(report).toEqual({
      version: 1,
      mode: 'shadow',
      summary: {
        operations: 5,
        status: { mapped: 3, unmapped: 1, stale: 1 },
        decisions: { allow: 1, confirm: 2, deny: 2 },
        reasons: { conditional: 1, mapped: 2, stale: 1, unmapped: 1 },
      },
    });
    expect(JSON.stringify(report)).not.toMatch(/Document|Contact/);
    expect(() => policyReport(operations, ['--summary', '{}'])).toThrow(
      /--summary alone/
    );
  });

  test('an operation grant alone does not disclose phone numbers', async () => {
    const { macro, requests } = macroAnswering(() =>
      Response.json({ phones: [] })
    );
    const op = operation('Contact.readPhones');
    const options = {
      macro,
      catalog,
      classes: handleClasses,
      validators,
      operation: op,
      input: { contact: 'contact-1' },
    };
    const policy: PolicyControl = { mode: 'enforce', operations: [op.name] };
    const blocked = await runOperation({ ...options, policy });
    expect(blocked.structuredContent).toMatchObject({
      error: { code: 'forbidden' },
    });
    expect(requests).toEqual([]);
    const confirm = vi.fn(async () => true);
    const allowed = await runOperation({
      ...options,
      policy: { ...policy, confirm },
    });
    expect(allowed.isError).toBeUndefined();
    expect(confirm).toHaveBeenCalledExactlyOnceWith({
      decision: 'confirm',
      reason: 'mapped',
      effects: ['contact.readPhones'],
    });
    expect(requests.map((r) => r.url)).toEqual([
      'https://storage.test/crm/contacts/contact-1/phones',
    ]);
  });

  test('a spreadsheet read grant does not permit hypothetical calculations on the same workbook', async () => {
    const { macro, requests } = macroAnswering(() =>
      Response.json({ action: 'read', sheets: [] })
    );
    const policy: PolicyControl = {
      mode: 'enforce',
      operations: ['Spreadsheet.read', 'Spreadsheet.calculate'],
      effects: ['spreadsheet.read'],
    };
    const options = {
      macro,
      catalog,
      classes: handleClasses,
      validators,
      policy,
    };
    const input = { spreadsheet: 'sheet-1' };
    const result = await runOperation({
      ...options,
      operation: operation('Spreadsheet.read'),
      input,
    });
    expect(result.isError).toBeUndefined();
    const blocked = await runOperation({
      ...options,
      operation: operation('Spreadsheet.calculate'),
      input: { ...input, formulas: ['=1+1'] },
    });
    expect(blocked.structuredContent).toMatchObject({
      error: { code: 'forbidden' },
    });
    expect(requests.map((r) => [r.method, r.url])).toEqual([
      ['POST', 'https://storage.test/documents/sheet-1/spreadsheet/read'],
    ]);
  });

  test('a reviewed slug lookup still rejects a malformed document response', async () => {
    const { macro, requests } = macroAnswering(() =>
      Response.json({ data: {} })
    );
    const op = operation('documents.byTeamSlug');
    const result = await runOperation({
      macro,
      catalog,
      classes: handleClasses,
      validators,
      operation: op,
      input: { slug: 'TASK-7' },
      policy: {
        mode: 'enforce',
        operations: [op.name],
        effects: ['document.lookupByTeamSlug'],
      },
    });
    expect(result.isError).toBe(true);
    expect(requests.map((r) => r.url)).toEqual([
      'https://storage.test/documents/slug/TASK-7',
    ]);
  });
});

describe('composed adapter requests', () => {
  test.each([
    {
      name: 'nullable strings preserve code point bounds',
      schema: {
        oneOf: [
          { type: 'string', minLength: 1, maxLength: 1 },
          { type: 'null' },
        ],
      },
      accept: ['x', '🚀', null],
      reject: ['', 'xx', 1],
    },
    {
      name: 'exclusive numeric branches reject overlapping integers',
      schema: { oneOf: [{ type: 'integer' }, { type: 'number' }] },
      accept: [1.5],
      reject: [1, Number.MAX_SAFE_INTEGER + 1, '1', null],
    },
    {
      name: 'inclusive numeric branches allow overlapping integers',
      schema: {
        anyOf: [
          { type: 'integer', minimum: 1 },
          { type: 'number', maximum: 0 },
        ],
      },
      accept: [1, 0, -0.5],
      reject: [0.5, '1', null],
    },
    {
      name: 'closing open branches cannot make ambiguous objects valid',
      schema: {
        oneOf: [
          { type: 'object', properties: { a: { type: 'integer' } } },
          { type: 'object', properties: { b: { type: 'integer' } } },
          { type: 'string' },
        ],
      },
      accept: ['ok'],
      reject: [{ a: 1 }, { b: 1 }, { a: 1, b: 1 }, {}],
    },
    {
      name: 'nested closure does not change the original branch count',
      schema: {
        oneOf: [
          {
            type: 'object',
            properties: {
              data: { type: 'object', properties: { a: { type: 'integer' } } },
            },
          },
          {
            type: 'object',
            properties: {
              data: { type: 'object', properties: { b: { type: 'integer' } } },
            },
          },
          { type: 'string' },
        ],
      },
      accept: ['ok'],
      reject: [{ data: { a: 1 } }, { data: { b: 1 } }, {}],
    },
    {
      name: 'required tags separate formatted branches without changing cardinality',
      schema: {
        oneOf: [
          {
            type: 'object',
            required: ['kind', 'at'],
            properties: {
              kind: { type: 'string', enum: ['time'] },
              at: { type: 'string', format: 'date-time' },
            },
          },
          {
            type: 'object',
            required: ['kind', 'at'],
            properties: {
              kind: { type: 'string', enum: ['text'] },
              at: { type: 'string' },
            },
          },
        ],
      },
      accept: [
        { kind: 'time', at: '2026-01-01T00:00:00Z' },
        { kind: 'text', at: 'tomorrow' },
      ],
      reject: [{ at: 'tomorrow' }, { kind: 'time', at: 'tomorrow' }],
    },
    {
      name: 'allOf joins object fields and intersects shared constraints',
      schema: {
        allOf: [
          {
            type: 'object',
            required: ['title'],
            properties: {
              title: { type: 'string', minLength: 2 },
              score: { type: 'integer', minimum: 1 },
            },
          },
          {
            type: 'object',
            required: ['kind'],
            properties: {
              kind: { type: 'string', enum: ['note'] },
              score: { type: 'integer', maximum: 3 },
            },
          },
        ],
      },
      accept: [{ title: 'ok', kind: 'note', score: 2 }],
      reject: [
        { title: 'x', kind: 'note' },
        { title: 'ok' },
        { title: 'ok', kind: 'note', score: 0 },
        { title: 'ok', kind: 'note', score: 4 },
        { title: 'ok', kind: 'note', hidden: true },
      ],
    },
    {
      name: 'allOf cannot extend an explicitly closed source object',
      schema: {
        allOf: [
          {
            type: 'object',
            additionalProperties: false,
            required: ['a'],
            properties: { a: { type: 'integer' } },
          },
          { type: 'object', properties: { b: { type: 'integer' } } },
        ],
      },
      accept: [{ a: 1 }],
      reject: [{ a: 1, b: 2 }, {}],
    },
    {
      name: 'literal choices cannot bypass type or range constraints',
      schema: { type: 'integer', enum: [-1, 2, 3.5], minimum: 0 },
      accept: [2],
      reject: [-1, 3.5, 0, '2'],
    },
    {
      name: 'array elements keep their union and item bounds',
      schema: {
        type: 'array',
        minItems: 1,
        maxItems: 2,
        items: { oneOf: [{ type: 'string', minLength: 1 }, { type: 'null' }] },
      },
      accept: [['ok', null], [null]],
      reject: [[], [''], [1], ['a', 'b', 'c']],
    },
    {
      name: 'tagged object variants retain their distinct required fields',
      schema: {
        oneOf: [
          {
            type: 'object',
            required: ['kind', 'text'],
            properties: {
              kind: { type: 'string', enum: ['text'] },
              text: { type: 'string' },
            },
          },
          {
            type: 'object',
            required: ['kind', 'count'],
            properties: {
              kind: { type: 'string', enum: ['count'] },
              count: { type: 'integer' },
            },
          },
        ],
      },
      accept: [
        { kind: 'text', text: 'ok' },
        { kind: 'count', count: 1 },
      ],
      reject: [
        { kind: 'text', count: 1 },
        { kind: 'count' },
        { kind: 'text', text: 'ok', count: 1 },
      ],
    },
  ])('$name', ({ schema, accept, reject }) => {
    const { adapters, rejected } = generateAdapters([
      {
        service: 'notes',
        document: {
          openapi: '3.1.0',
          paths: {
            '/items': {
              post: {
                operationId: 'write',
                requestBody: {
                  required: true,
                  content: { 'application/json': { schema } },
                },
              },
            },
          },
        },
      },
    ]);
    expect(rejected).toEqual([]);
    const [adapter] = adapters;
    expect.assert(adapter);
    for (const body of accept)
      expect(planRequest(adapter, { body }).body).toBe(JSON.stringify(body));
    for (const body of reject)
      expect(() => planRequest(adapter, { body })).toThrow(
        'Invalid adapter input'
      );
  });

  test('schema references retain sibling constraints and follow local aliases', () => {
    const document = {
      openapi: '3.1.0',
      components: {
        schemas: {
          Name: { type: 'string', maxLength: 3 },
          Alias: { $ref: '#/components/schemas/Name' },
        },
      },
      paths: {
        '/items': {
          post: {
            operationId: 'write',
            requestBody: {
              required: true,
              content: {
                'application/json': {
                  schema: { $ref: '#/components/schemas/Alias', minLength: 2 },
                },
              },
            },
          },
        },
      },
    };
    const { adapters, rejected } = generateAdapters([
      { service: 'notes', document },
    ]);
    expect(rejected).toEqual([]);
    const [adapter] = adapters;
    expect.assert(adapter);
    expect(planRequest(adapter, { body: 'abc' }).body).toBe('"abc"');
    for (const body of ['a', 'abcd'])
      expect(() => planRequest(adapter, { body })).toThrow();
  });
});
