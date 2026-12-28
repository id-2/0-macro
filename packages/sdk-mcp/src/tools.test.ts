import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, test } from 'vitest';
import { z } from 'zod';
import { adapterDigest, adapterTools } from '../scripts/adapter-tools';
import {
  compareEffects,
  effectReport,
  snapshot,
  summarizeEffects,
} from '../scripts/effect-report';
import { describeOperation, preview } from '../scripts/effects';
import { hostData, hostRequirements } from '../scripts/host-data';
import { generateAdapters, planRequest } from '../scripts/openapi';
import { attachEffects } from '../scripts/policy';
import { profileCandidate } from '../scripts/profile';
import { classifyProposal } from '../scripts/proposals';
import { httpRoutes } from '../scripts/routes';
import { rustEvidence } from '../scripts/rust-evidence';
import type { Operation } from './catalog';
import { catalog } from './generated/catalog';
import { policyAllows } from './policy';
import { buildTools, type Tool, type ToolGrouping } from './tools';

/** `value` without `description` strings, with object keys sorted. */
function canonical(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(canonical);
  if (typeof value !== 'object' || value === null) return value;
  return Object.fromEntries(
    Object.entries(value)
      .filter(
        ([key, item]) => key !== 'description' || typeof item !== 'string'
      )
      .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
      .map(([key, item]) => [key, canonical(item)])
  );
}

/**
 * What MCP's `tools/list` sends for each tool: its name, title and hints, the
 * operations it carries, and a hash of its input schema, so a schema change
 * shows as a changed hash without snapshotting every schema. Descriptions are
 * the SDK's TSDoc and would make every doc edit a snapshot update, so they
 * are left out of the hash too. One line per tool keeps diffs to the tools
 * that changed.
 */
function listed(tools: readonly Tool[]) {
  return tools.map(({ name, title, inputSchema, annotations, operations }) => ({
    name,
    title,
    annotations,
    operations: [...operations.keys()],
    schema: createHash('sha256')
      .update(JSON.stringify(canonical(inputSchema)))
      .digest('hex')
      .slice(0, 16),
  }));
}

describe('buildTools', () => {
  test.each(['entity', 'method'] satisfies ToolGrouping[])(
    'the %s onboarding tools can guide and import without offering human-only actions',
    (grouping) => {
      const tools = buildTools(catalog, grouping);
      const byOperation = new Map(
        tools.flatMap((tool) =>
          [...tool.operations.keys()].map((name) => [name, tool] as const),
        ),
      );
      expect(
        byOperation.get('onboarding.status')?.annotations.readOnlyHint,
      ).toBe(true);
      expect(
        byOperation.get('onboarding.connections')?.annotations.readOnlyHint,
      ).toBe(true);
      for (const operation of [
        'onboarding.start',
        'onboarding.advance',
        'onboarding.requestConnections',
        'onboarding.applyWorkspace',
        'memory.import',
        'agentSessions.import',
      ]) {
        expect(byOperation.get(operation)?.annotations.readOnlyHint).toBe(
          false,
        );
      }
      expect(byOperation.has('onboarding.rollback')).toBe(false);
    },
  );

  for (const grouping of ['entity', 'method'] satisfies ToolGrouping[]) {
    test(`the ${grouping} tool list matches its snapshot`, async () => {
      await expect(
        `[\n${listed(buildTools(catalog, grouping))
          .map((tool) => JSON.stringify(tool))
          .join(',\n')}\n]\n`
      ).toMatchFileSnapshot(`./__snapshots__/tools.${grouping}.json`);
    });
  }

  test('an entity tool holds one hint class and sets every hint', () => {
    const tools = buildTools(catalog, 'entity');
    const read = tools.find((tool) => tool.name === 'documents_read');
    const write = tools.find((tool) => tool.name === 'documents_write');
    const taskWrite = tools.find((tool) => tool.name === 'tasks_write');
    const create = buildTools(catalog, 'method').find(
      (tool) => tool.name === 'tasks-create'
    );
    const remove = tools.find((tool) => tool.name === 'documents_delete');

    expect(read?.annotations).toMatchObject({
      readOnlyHint: true,
      destructiveHint: false,
      openWorldHint: false,
    });
    // Edits can overwrite, and a change reaches collaborators.
    expect(write?.annotations).toMatchObject({
      readOnlyHint: false,
      destructiveHint: true,
      openWorldHint: true,
    });
    // A grouped task tool also edits templates, time entries and planned
    // sessions, so the whole tool is destructive.
    expect([...(taskWrite?.operations.keys() ?? [])]).toEqual([
      'PlannedSession.log',
      'PlannedSession.move',
      'PlannedSession.startTimer',
      'Task.addBlockers',
      'Task.addDependents',
      'Task.logTime',
      'Task.planTime',
      'Task.removeBlockers',
      'Task.removeDependents',
      'Task.setCustomer',
      'Task.setPriority',
      'Task.setStatus',
      'Task.startTimer',
      'tasks.create',
      'tasks.createStatus',
      'TaskTemplate.update',
      'taskTemplates.create',
      'TimeEntry.edit',
      'Timer.stop',
    ]);
    expect(taskWrite?.annotations).toMatchObject({
      readOnlyHint: false,
      destructiveHint: true,
      openWorldHint: true,
    });
    // Only creating something new isn't destructive.
    expect([...(create?.operations.keys() ?? [])]).toEqual(['tasks.create']);
    expect(create?.annotations).toMatchObject({
      readOnlyHint: false,
      destructiveHint: false,
      openWorldHint: true,
    });
    expect(remove?.annotations).toMatchObject({
      readOnlyHint: false,
      destructiveHint: true,
    });
    for (const tool of tools)
      for (const operation of tool.operations.values())
        expect(`${operation.group}_${operation.hint}`).toBe(tool.name);
  });

  test('sending email is its own destructive, open-world tool, apart from deleting', () => {
    const tools = buildTools(catalog, 'entity');
    const send = tools.find((tool) => tool.name === 'email_send');
    const remove = tools.find((tool) => tool.name === 'email_delete');

    expect(send?.annotations).toEqual({
      title: 'email: send',
      readOnlyHint: false,
      destructiveHint: true,
      idempotentHint: false,
      openWorldHint: true,
    });
    expect([...(send?.operations.keys() ?? [])]).toContain('email.send');
    expect([...(remove?.operations.keys() ?? [])]).not.toContain('email.send');
  });

  test('both groupings offer every operation exactly once', () => {
    for (const grouping of ['entity', 'method'] satisfies ToolGrouping[]) {
      const offered = buildTools(catalog, grouping).flatMap((tool) => [
        ...tool.operations.keys(),
      ]);
      expect(offered.sort()).toEqual(
        catalog.operations.map((operation) => operation.name).sort()
      );
    }
  });
  test('descriptions name tools, not SDK namespaces or TSDoc links', () => {
    const tools = buildTools(catalog, 'entity');
    const text = JSON.stringify(
      tools.map(({ description, inputSchema }) => ({
        description,
        inputSchema,
      }))
    );
    expect(text).not.toMatch(/\{@link/);
    // `macro.web` alone is code mode's spelling; MCP gets `the web_* tools`.
    expect(text).not.toMatch(/`macro\.[a-z][A-Za-z]*`/);
    expect(
      tools.find((tool) => tool.name === 'ai_read')?.description
    ).toContain('the `images_*` tools');
  });

  test('every tool name says what it covers', () => {
    const names = buildTools(catalog, 'entity').map((tool) => tool.name);
    // Grab-bag and jargon groups the review called unclear.
    for (const unclear of ['core', 'foreign', 'harnesses'])
      expect(names.filter((name) => name.startsWith(`${unclear}_`))).toEqual(
        []
      );
    expect(names).toEqual(
      expect.arrayContaining([
        'account_managers_read',
        'comments_write',
        'linked_items_read',
        'agent_hosts_read',
        'web_read',
        'referrals_send',
        'teams_send',
      ])
    );
  });
});

describe('capability index', () => {
  test('keeps different paths with the same operation id and skips path metadata', () => {
    const routes = httpRoutes('sample', {
      paths: {
        '/first': { parameters: [], get: { operationId: 'state' } },
        '/second': { get: { operationId: 'state' } },
      },
    });
    expect(routes.map((route) => route.key)).toEqual([
      'sample GET /first',
      'sample GET /second',
    ]);
  });

  test('retains compound requirements and ignores identifiers in prose', () => {
    const source = `interface HostData {
      sessions: {
        /** \`sessions.read\` + \`sessions.start\`: returns \`id\`. */
        fork(): void;
      };
    }`;
    const { calls } = hostData(
      source,
      "type Capability = 'sessions.read' | 'sessions.start';"
    );
    expect(calls).toMatchObject([
      {
        name: 'sessions.fork',
        capabilities: ['sessions.read', 'sessions.start'],
      },
    ]);
    expect(() =>
      hostData(source, "type Capability = 'sessions.read';")
    ).toThrow('Invalid capability for sessions.fork');
  });

  test('follows the document text fallback and keeps the external download visible', () => {
    const output = execFileSync(
      'bun',
      ['scripts/generate.ts', '--capabilities', 'Document.content'],
      {
        cwd: new URL('../', import.meta.url),
        encoding: 'utf8',
        timeout: 45_000,
      }
    );
    const result: unknown = JSON.parse(output);
    expect(result).toMatchObject({
      operations: [
        {
          name: 'Document.content',
          routeKeys: [
            'storage GET /documents/{document_id}/export',
            'storage GET /documents/{document_id}/text-content',
          ],
        },
      ],
      missingRoutes: [],
    });
    const { definitions } = z
      .object({
        definitions: z.record(
          z.string(),
          z.object({
            name: z.string(),
            boundaries: z.array(z.object({ expression: z.string() })),
          })
        ),
      })
      .parse(result);
    const download = Object.values(definitions).find(
      (node) => node.name === 'download'
    );
    expect(download?.boundaries).toContainEqual({ expression: 'fetch' });
  }, 60_000);
});

describe('effect coverage', () => {
  test('keeps missing and different declarations separate from matching ones', () => {
    const matching = {
      documented: ['tasks.read'],
      broker: 'tasks.read',
      testing: 'tasks.read',
      differs: false,
    };
    expect(
      summarizeEffects(
        [
          { status: 'mapped' },
          { status: 'unmapped' },
          { status: 'stale' },
          { status: 'unmapped' },
        ],
        [
          matching,
          {
            ...matching,
            documented: ['tasks.read', 'tasks.write'],
            differs: true,
          },
          { ...matching, broker: null, differs: true },
          { ...matching, documented: [], differs: true },
          { ...matching, testing: null, differs: true },
          { ...matching, testing: 'tasks.write', differs: true },
        ]
      )
    ).toEqual({
      version: 1,
      scope: 'summary',
      sdk: { total: 4, mapped: 1, unmapped: 2, stale: 1 },
      host: { total: 6, matching: 1, different: 2, missing: 3 },
    });
  });
});

describe('effect registry', () => {
  let report: z.infer<typeof snapshot>;

  beforeAll(() => {
    const output = execFileSync('bun', ['scripts/generate.ts', '--effects'], {
      cwd: new URL('../', import.meta.url),
      encoding: 'utf8',
      maxBuffer: 8 * 1024 * 1024,
      timeout: 45_000,
    });
    report = snapshot.parse(JSON.parse(output));
  }, 60_000);

  test('summarizes the generated registry without changing the full snapshot', () => {
    const output = execFileSync(
      'bun',
      ['scripts/generate.ts', '--effects', '--summary'],
      {
        cwd: new URL('../', import.meta.url),
        encoding: 'utf8',
        timeout: 45_000,
      }
    );
    expect(JSON.parse(output)).toEqual(
      summarizeEffects(report.operations, report.host)
    );
    expect(() => snapshot.parse(JSON.parse(output))).toThrow();
  }, 60_000);

  test('a generated profile distinguishes branches and shows broader host grants', async () => {
    const deletion = catalog.operations.find(
      (op) => op.name === 'Document.delete'
    );
    expect.assert(deletion);
    const candidate = profileCandidate(catalog.operations, report.host, {
      sdk: [{ name: deletion.name, options: {} }],
      host: ['sessions.fork', 'sessions.setTask'],
    });
    expect(candidate.extension.capabilities).toEqual([
      'sessions.link',
      'sessions.read',
      'sessions.start',
      'tasks.write',
    ]);
    expect(candidate.extension.additionalMethods).toContain('tasks.update');
    const profile = {
      ...candidate.worker,
      mode: 'enforce',
      confirm: async () => true,
    } as const;
    expect(await policyAllows(deletion, {}, profile)).toBe(true);
    const purge = { opts: { permanent: true } };
    expect(await policyAllows(deletion, purge, profile)).toBe(false);
    const permanent = profileCandidate(catalog.operations, report.host, {
      sdk: [{ name: deletion.name, options: purge }],
    });
    expect(permanent.requiresApproval).toBe(true);
    expect(
      await policyAllows(deletion, purge, {
        ...permanent.worker,
        mode: 'enforce',
      })
    ).toBe(false);
  });

  test('a profile refuses ambiguous, unreviewed or unsupported requests as a unit', () => {
    const select = (input: unknown) =>
      profileCandidate(catalog.operations, report.host, input);
    for (const name of [
      'Document.comments',
      'Contact.readPhones',
      'Document.delete',
      'unknown',
    ]) {
      expect(() =>
        select({ sdk: [{ name: 'Document.permission' }, { name }] })
      ).toThrow();
    }
    expect(() => select({ host: ['unknown'] })).toThrow();
    expect(() => select({ host: ['tasks.list', 'tasks.list'] })).toThrow();
    const changed = report.host.map((row) =>
      row.name === 'sessions.fork' ? { ...row, testing: 'sessions.write' } : row
    );
    expect(() =>
      profileCandidate(catalog.operations, changed, {
        host: ['sessions.fork'],
      })
    ).toThrow();
  });

  test('keeps both deletion paths until supplied options select one', () => {
    const op = report.operations.find(
      (entry) => entry.name === 'Document.delete'
    );
    expect.assert(op);
    expect(op.effects).toHaveLength(2);
    expect(preview(op, {})).toMatchObject({
      kind: 'document.trash',
      documentAccess: 'owner',
    });
    expect(preview(op, { opts: { permanent: false } }).kind).toBe(
      'document.trash'
    );
    expect(preview(op, { opts: { permanent: true } }).kind).toBe(
      'document.purge'
    );
    expect(() => preview(op, { permanent: true })).toThrow();
    expect(() => preview(op, { opts: { permanent: 'false' } })).toThrow();
    expect(() => preview({ ...op, effects: null }, {})).toThrow(
      'No current rule'
    );
  });

  test('omitting a level revokes a direct grant across shared receivers', () => {
    for (const name of ['Project.access.grant', 'Document.access.grant']) {
      const op = report.operations.find((entry) => entry.name === name);
      expect.assert(op);
      expect(preview(op, {}).kind).toBe('access.revokeDirect');
      expect(preview(op, { accessLevel: null }).kind).toBe(
        'access.revokeDirect'
      );
      expect(preview(op, { accessLevel: 'view' }).kind).toBe(
        'access.setDirect'
      );
      expect(() => preview(op, { accessLevel: 'owner' })).toThrow();
    }
  });

  test('does not treat a read hint as proof of no other effects', () => {
    const read = report.operations.find(
      (entry) => entry.name === 'Document.content'
    );
    expect(read).toMatchObject({
      hint: 'read',
      effects: [
        { kind: 'document.read' },
        { kind: 'document.download', when: 'text is null' },
      ],
    });
    expect(
      report.operations.find((entry) => entry.name === 'Document.webUrl')
    ).toMatchObject({ hint: 'read', status: 'unmapped', effects: null });
  });

  test('withholds labels after helper changes and ignores line movement', () => {
    const op = report.operations.find(
      (entry) => entry.name === 'Document.content'
    );
    expect.assert(op);
    const operation = {
      ...op,
      definition: 'root',
      method: 'document-content',
      groupDifferences: [],
    };
    const node = {
      file: 'src/sample.ts',
      line: 1,
      name: 'read',
      sha256: 'a'.repeat(64),
      calls: ['helper'],
      requests: [],
      boundaries: [],
    };
    const helper = { ...node, name: 'download', calls: ['root'] };
    const graph = { definitions: { root: node, helper }, missingRoutes: [] };
    const changed = describeOperation(graph, operation);
    expect(changed).toMatchObject({ status: 'stale', effects: null });
    helper.line = 100;
    expect(describeOperation(graph, operation)).toEqual(changed);
    helper.sha256 = 'b'.repeat(64);
    expect(describeOperation(graph, operation).fingerprint).not.toBe(
      changed.fingerprint
    );
    const review = {
      ...changed,
      status: 'mapped' as const,
      effects: [{ kind: 'document.read' as const }],
    };
    const evidence: Parameters<typeof classifyProposal>[2] = {
      routes: [],
      boundaries: [],
    };
    expect(classifyProposal(review, operation, evidence).status).toBe('mapped');
    evidence.routes.push({
      key: 'storage GET /sample',
      client: 'getSample',
      activity: 'read',
      file: 'src/sample.ts',
      line: 1,
      branches: [],
      operationId: 'get_sample',
      deprecated: false,
      rust: {
        file: 'sample.rs',
        line: 1,
        access: [],
        responseShape: { declared: 'String', jsonType: 'Response' },
      },
    });
    expect(classifyProposal(review, operation, evidence)).toMatchObject({
      status: 'review',
      effects: [],
      reasons: expect.arrayContaining(['response-shape']),
    });
  });

  test('compares named entries despite reordering and rejects incomplete baselines', () => {
    const baseline = structuredClone(report);
    baseline.operations.reverse();
    expect(compareEffects(baseline, report)).toEqual({
      operations: [],
      host: [],
    });
    const removed = baseline.operations.pop();
    expect.assert(removed);
    expect(() => compareEffects(baseline, report)).toThrow('Incomplete');
    baseline.operations.push({ ...removed, name: 'previous.operation' });
    const call = baseline.host[0];
    expect.assert(call);
    call.broker = null;
    expect(compareEffects(baseline, report)).toMatchObject({
      operations: expect.arrayContaining([
        { name: removed.name, before: null, after: removed },
        expect.objectContaining({ name: 'previous.operation', after: null }),
      ]),
      host: [{ name: call.name, before: { broker: null } }],
    });
    baseline.operations.push(removed, removed);
    baseline.operationCount += 2;
    expect(() => compareEffects(baseline, report)).toThrow('Duplicate entry');
  });

  test('rejects an unfinished permission table even when the parsed entry matches', () => {
    const documents = {
      capabilities: ['tasks.read'],
      calls: [{ name: 'tasks.get', capabilities: ['tasks.read'], line: 1 }],
    };
    const incomplete = "const DATA_CAPABILITIES = {'tasks.get': 'tasks.read'";
    expect(() =>
      hostRequirements(documents, incomplete, incomplete + '};')
    ).toThrow('Invalid TypeScript in broker.ts');
  });

  test('keeps compound host requirements and missing table entries visible', () => {
    const documented = {
      capabilities: ['sessions.read', 'sessions.start'],
      calls: [
        {
          name: 'sessions.fork',
          capabilities: ['sessions.start', 'sessions.read'],
          line: 1,
        },
      ],
    };
    const web =
      "const DATA_CAPABILITIES = { 'sessions.fork': 'sessions.start' } as const;";
    const tests = 'const DATA_CAPABILITIES = {};';
    expect(hostRequirements(documented, web, tests)).toEqual([
      {
        name: 'sessions.fork',
        documented: ['sessions.read', 'sessions.start'],
        broker: 'sessions.start',
        testing: null,
        differs: true,
      },
    ]);
    expect(() =>
      hostRequirements(documented, web, 'const DATA_CAPABILITIES = {...data};')
    ).toThrow('Expected literal');
  });

  test('attaches review fingerprints only to mapped operations and names bad report arguments', () => {
    const output = execFileSync(
      'bun',
      ['scripts/generate.ts', '--capabilities', 'Document.content'],
      {
        cwd: new URL('../', import.meta.url),
        encoding: 'utf8',
        timeout: 45_000,
      }
    );
    const slice = z
      .object({
        operations: z.array(
          z.object({
            name: z.string(),
            definition: z.string(),
            hint: z.enum(['read', 'write', 'send', 'delete']),
            group: z.string(),
            method: z.string(),
            annotations: z.object({
              title: z.string(),
              readOnlyHint: z.boolean(),
              destructiveHint: z.boolean(),
              idempotentHint: z.boolean(),
              openWorldHint: z.boolean(),
            }),
            groupDifferences: z.array(
              z.enum([
                'readOnlyHint',
                'destructiveHint',
                'idempotentHint',
                'openWorldHint',
              ])
            ),
            routeKeys: z.array(z.string()),
          })
        ),
        definitions: z.record(
          z.string(),
          z.object({
            file: z.string(),
            line: z.number(),
            name: z.string(),
            sha256: z.string(),
            calls: z.array(z.string()),
            requests: z.array(
              z.object({
                key: z.string(),
                client: z.string(),
                activity: z.string().optional(),
              })
            ),
            boundaries: z.array(
              z.object({ line: z.number(), expression: z.string() })
            ),
          })
        ),
        missingRoutes: z.array(z.string()),
      })
      .parse(JSON.parse(output));
    const [entry] = slice.operations;
    const contentOp = catalog.operations.find(
      (op) => op.name === 'Document.content'
    );
    const unmappedBase = catalog.operations.find(
      (op) => op.name === 'Document.webUrl'
    );
    expect.assert(entry && contentOp && unmappedBase);

    const strip = ({
      shadowEffects: _effects,
      reviewFingerprint: _fingerprint,
      ...rest
    }: Operation): Operation => structuredClone(rest);

    const mapped = strip(contentOp);
    const unmapped = strip(unmappedBase);
    attachEffects([mapped, unmapped], {
      ...slice,
      operations: [entry, { ...entry, name: unmapped.name }],
    });
    expect(mapped.shadowEffects).toEqual(contentOp.shadowEffects);
    expect(mapped.reviewFingerprint).toBe(contentOp.reviewFingerprint);
    expect(mapped.reviewFingerprint).toMatch(/^[a-f0-9]{64}$/);
    expect(unmapped.shadowEffects).toBeUndefined();
    expect(unmapped.reviewFingerprint).toBeUndefined();

    const stale = strip(contentOp);
    attachEffects([stale], { ...slice, missingRoutes: [...entry.routeKeys] });
    expect(stale.shadowEffects).toBeNull();
    expect(stale.reviewFingerprint).toBeUndefined();

    const sdkRoot = fileURLToPath(new URL('../../sdk/', import.meta.url));
    const documentedHost = hostData(
      readFileSync(join(sdkRoot, '../extension-sdk/src/index.ts'), 'utf8'),
      readFileSync(
        join(sdkRoot, '../extension-sdk/src/generated/manifest.ts'),
        'utf8'
      )
    );
    expect(() =>
      effectReport(sdkRoot, slice, ['--summary', 'unexpected'])
    ).toThrow('Expected');
    expect(() =>
      effectReport(sdkRoot, slice, ['Document.content', '{bad-json'])
    ).toThrow(/Invalid options JSON for Document\.content/);
    expect(() =>
      effectReport(sdkRoot, { ...slice, documentedHost }, [
        '--diff',
        '/nonexistent/missing-effects.json',
      ])
    ).toThrow(/Invalid --diff snapshot \/nonexistent\/missing-effects\.json/);
  }, 60_000);
});

describe('Rust route evidence', () => {
  test('resolves access extractors only for exact API declarations', () => {
    const sdk = fileURLToPath(new URL('../../sdk/', import.meta.url));
    const soft = 'storage DELETE /documents/{document_id}';
    const hard = soft + '/permanent';
    const text = 'storage GET /documents/{document_id}/text-content';
    const evidence = rustEvidence(sdk, [
      { key: soft, service: 'storage', operationId: 'delete_document' },
      {
        key: hard,
        service: 'storage',
        operationId: 'permanently_delete_document',
      },
      {
        key: text,
        service: 'storage',
        operationId: 'get_document_text_content',
      },
      {
        key: 'storage PUT /documents/{document_id}/revert_delete',
        service: 'storage',
        operationId: 'delete_document',
      },
      {
        key: 'auth DELETE /documents/{document_id}',
        service: 'auth',
        operationId: 'delete_document',
      },
    ]);
    expect(evidence.size).toBe(3);
    expect(evidence.get(soft)?.access).toEqual(['OwnerAccessLevel']);
    expect(evidence.get(hard)?.access).toEqual(['OwnerAccessLevel']);
    expect(evidence.get(soft)?.file).not.toBe(evidence.get(hard)?.file);
    expect(evidence.get(text)?.access).toEqual(['ViewAccessLevel']);
  });
});

describe('effect proposals CLI', () => {
  const strings = z.array(z.string());
  const schema = z.object({
    summary: z.record(z.string(), z.number()),
    operations: z.array(
      z.object({
        name: z.string(),
        status: z.enum(['mapped', 'stale', 'proposed', 'review']),
        fingerprint: z.string(),
        effects: strings,
        reasons: strings,
        reuse: strings,
        routes: z.array(
          z.object({
            operationId: z.string().nullable(),
            rust: z
              .object({
                access: strings,
                responseShape: z
                  .object({ declared: z.string(), jsonType: z.string() })
                  .optional(),
              })
              .nullable(),
          })
        ),
      })
    ),
    groups: z.array(
      z.object({
        fingerprint: z.string(),
        effect: z.string(),
        names: strings,
      })
    ),
  });
  let report: z.infer<typeof schema>;

  beforeAll(() => {
    const output = execFileSync('bun', ['scripts/generate.ts', '--proposals'], {
      cwd: new URL('../', import.meta.url),
      encoding: 'utf8',
      maxBuffer: 8 * 1024 * 1024,
      timeout: 45_000,
    });
    report = schema.parse(JSON.parse(output));
  }, 60_000);

  test('counts each operation once, even when two Rust handlers back it', () => {
    const { operations, summary } = report;
    expect(operations).toHaveLength(catalog.operations.length);
    expect(summary).toMatchObject({
      total: operations.length,
      mapped: operations.filter((op) => op.status === 'mapped').length,
      stale: operations.filter((op) => op.status === 'stale').length,
      review: operations.filter((op) => op.status === 'review').length,
      proposed: operations.filter((op) => op.status === 'proposed').length,
      withRust: operations.filter((op) => op.routes.some((route) => route.rust))
        .length,
    });
    const deletion = operations.find((op) => op.name === 'Document.delete');
    expect(deletion).toMatchObject({
      status: 'mapped',
      routes: expect.arrayContaining([
        {
          operationId: 'delete_document',
          rust: { access: ['OwnerAccessLevel'] },
        },
        {
          operationId: 'permanently_delete_document',
          rust: { access: ['OwnerAccessLevel'] },
        },
      ]),
    });
  });

  test('maps a scalar response once its Rust body matches its JSON type', () => {
    const shortId = report.operations.find(
      (op) => op.name === 'Document.shortId'
    );
    expect(shortId).toMatchObject({
      status: 'mapped',
      effects: ['document.read'],
      reasons: [],
      routes: [
        {
          operationId: 'get_document_short_id',
          rust: {
            access: ['ViewAccessLevel'],
          },
        },
      ],
    });
    expect(shortId?.routes[0]?.rust?.responseShape).toBeUndefined();
  });

  test('groups only proposals and keeps route analogues advisory', () => {
    const { operations, groups } = report;
    const proposed = operations.filter((op) => op.status === 'proposed');
    expect(groups.flatMap((group) => group.names).sort()).toEqual(
      proposed.map((op) => op.name).sort()
    );
    const favorite = proposed.find((op) => op.name === 'Document.favorite');
    expect.assert(favorite);
    expect(
      groups.find((group) => group.fingerprint === favorite.fingerprint)
    ).toMatchObject({
      effect: 'storage.added',
      names: expect.arrayContaining(['Document.favorite', 'Project.favorite']),
    });
    expect(
      proposed.find((op) => op.name === 'AgentSession.shareWithChannel')
    ).toMatchObject({
      effects: ['storage.shared'],
      reuse: ['Document.shareWithChannel'],
    });
    expect(
      operations.find((op) => op.name === 'macro.myPrincipalId')
    ).toMatchObject({
      status: 'review',
      effects: [],
      reasons: expect.arrayContaining(['multiple-routes']),
    });
  });
});

describe('OpenAPI adapter generation', () => {
  const byId = {
    name: 'id',
    in: 'path',
    required: true,
    schema: { type: 'string' },
  };
  const document = {
    openapi: '3.1.0',
    servers: [{ url: 'https://ignored.invalid' }],
    components: {
      schemas: {
        Note: {
          type: 'object',
          required: ['text'],
          properties: {
            text: { type: 'string', minLength: 1 },
            tags: { type: 'array', items: { type: 'string' } },
          },
        },
      },
      parameters: { Id: byId },
      requestBodies: {
        Payload: {
          required: true,
          content: {
            'application/json': {
              schema: { $ref: '#/components/schemas/Note' },
            },
          },
        },
      },
    },
    paths: {
      '/notes/{id}': {
        parameters: [{ $ref: '#/components/parameters/Id' }],
        post: {
          operationId: 'add_note',
          parameters: [
            {
              name: 'limit',
              in: 'query',
              schema: { type: 'integer', minimum: 1 },
            },
            {
              name: 'label',
              in: 'query',
              schema: { type: 'array', items: { type: 'string' } },
            },
          ],
          requestBody: { $ref: '#/components/requestBodies/Payload' },
        },
      },
    },
  };

  test('adapter tools require pinned descriptors and honor revocation', () => {
    const { adapters } = generateAdapters([{ service: 'notes', document }]);
    const [adapter] = adapters;
    expect.assert(adapter);
    const pins = new Set([adapterDigest(adapter)]);
    const tools = adapterTools(adapters, pins);
    expect(tools.list()).toEqual([
      { name: adapter.name, inputSchema: adapter.inputSchema },
    ]);
    const changed = { ...adapter, path: '/other/{id}' };
    expect(adapterTools([changed], pins).list()).toEqual([]);
    const plan = () =>
      tools.plan(adapter.name, {
        path: { id: 'one' },
        body: { text: 'content' },
      });
    expect(plan().path).toBe('/notes/one');
    pins.clear();
    expect(tools.list()).toEqual([]);
    expect(plan).toThrow('unavailable');
  });

  test('unconstrained properties accept any JSON value inside a closed object', () => {
    const spec = structuredClone(document);
    Object.assign(spec.components.schemas.Note.properties, {
      extra: {},
      metadata: { description: 'free-form metadata' },
    });
    const { adapters, rejected } = generateAdapters([
      { service: 'notes', document: spec },
    ]);
    expect(rejected).toEqual([]);
    const [adapter] = adapters;
    expect.assert(adapter);
    const metadata = { nested: [1, 'x', null, { ok: true }] };
    expect(
      JSON.parse(
        planRequest(adapter, {
          path: { id: 'one' },
          body: { extra: false, metadata, text: 'content' },
        }).body ?? ''
      )
    ).toEqual({ extra: false, metadata, text: 'content' });
    expect(() =>
      planRequest(adapter, {
        path: { id: 'one' },
        body: { metadata, text: 'content', hidden: true },
      })
    ).toThrow();
  });

  test('a trusted route accepts local references and escapes path, query and JSON independently', () => {
    const {
      adapters: [adapter],
    } = generateAdapters([{ service: 'notes', document }]);
    expect.assert(adapter);
    const body = { text: 'new "note"', tags: ['a', 'b'] };
    expect(
      planRequest(adapter, {
        path: { id: 'a b' },
        query: { limit: 1, label: ['x&y', 'z'] },
        body,
      })
    ).toEqual({
      service: 'notes',
      method: 'POST',
      path: '/notes/a%20b?limit=1&label=x%26y&label=z',
      body: JSON.stringify(body),
    });
  });

  test('rejects unexpected authority, traversal and invalid data before a transport receives a plan', () => {
    const {
      adapters: [adapter],
    } = generateAdapters([{ service: 'notes', document }]);
    expect.assert(adapter);
    const input = { path: { id: 'n' }, body: { text: 'ok' } };
    for (const fields of [
      { path: { id: '..' } },
      { path: { id: 'a/b' } },
      { path: { id: '%2e' } },
      { headers: {} },
      { path: {} },
      { service: 'elsewhere' },
      { body: { text: '' } },
      { body: { text: 'ok', hidden: true } },
      { query: { limit: 0 } },
      { query: { limit: 2.5 } },
      { query: { label: [] } },
      { body: undefined },
    ])
      expect(() => planRequest(adapter, { ...input, ...fields })).toThrow();
  });

  test('string bounds count Unicode code points in nested nullable arrays', () => {
    const spec = structuredClone(document);
    spec.openapi = '3.0.3';
    const { properties } = spec.components.schemas.Note;
    Object.assign(properties.text, { minLength: 2 });
    Object.assign(properties.tags.items, { nullable: true, maxLength: 1 });
    const {
      adapters: [adapter],
    } = generateAdapters([{ service: 'notes', document: spec }]);
    expect.assert(adapter);
    const plan = (text: string, tag: string) =>
      planRequest(adapter, {
        path: { id: 'one' },
        body: { text, tags: [tag, null] },
      });
    expect(plan('🚀x', '🚀').body).toEqual(
      JSON.stringify({ text: '🚀x', tags: ['🚀', null] })
    );
    expect(() => plan('🚀', 'x')).toThrow('Invalid adapter input');
    expect(() => plan('🚀x', '🚀x')).toThrow('Invalid adapter input');
  });

  test('isolates unsupported contracts without fetching references or exporting secrets', () => {
    const op = { operationId: 'item' };
    const item = { get: op };
    const parameter = (value: object) => ({
      get: { ...op, parameters: [value] },
    });
    const paths = {
      '/one': item,
      '/two': item,
      '/nested/{id}': item,
      '/header': parameter({ ...byId, in: 'header' }),
      '/remote': parameter({ $ref: 'https://ignored.invalid/spec' }),
      '/password': parameter({ ...byId, name: 'apiKey', in: 'query' }),
      '/named': parameter({ ...byId, name: 'signature', in: 'query' }),
      '/loop': parameter({
        ...byId,
        in: 'query',
        schema: { $ref: '#/components/schemas/Loop' },
      }),
      '//untrusted.invalid': item,
      '/upload': {
        post: {
          ...op,
          requestBody: { content: { 'multipart/form-data': {} } },
        },
      },
    };
    const spec = {
      openapi: '3.0.3',
      paths,
      components: {
        schemas: {
          Loop: {
            type: 'object',
            properties: { self: { $ref: '#/components/schemas/Loop' } },
          },
        },
        securitySchemes: {
          auth: { type: 'apiKey', name: 'signature', in: 'query' },
        },
      },
    };
    const sources = ['first', 'second'].map((service) => ({
      service,
      document: spec,
    }));
    const { adapters, rejected } = generateAdapters(sources);
    expect(new Set(adapters.map((a) => a.name)).size).toBe(4);
    expect(adapters.map((a) => a.path)).toEqual([
      '/one',
      '/two',
      '/one',
      '/two',
    ]);
    expect(rejected).toHaveLength(16);
    expect(rejected.map((r) => r.reason)).toContain('schema-budget');
    expect(() => generateAdapters([...sources, ...sources])).toThrow(
      'duplicate service'
    );
  });

  test('an open payload cannot be published as an empty JSON object', () => {
    const open = { type: 'object' };
    const inputs = {
      direct: open,
      nested: {
        type: 'object',
        properties: { args: { type: 'object', properties: {} } },
      },
      closed: { type: 'object', additionalProperties: false },
      formatted: {
        oneOf: [{ type: 'string', format: 'date-time' }, { type: 'string' }],
      },
      nestedFormatted: {
        oneOf: [
          {
            type: 'object',
            properties: { at: { type: 'string', format: 'date-time' } },
          },
          { type: 'object', properties: { at: { type: 'string' } } },
        ],
      },
    };
    const paths = Object.fromEntries(
      Object.entries(inputs).map(([operationId, schema]) => [
        '/' + operationId,
        {
          post: {
            operationId,
            requestBody: {
              required: true,
              content: { 'application/json': { schema } },
            },
          },
        },
      ])
    );
    const { adapters, rejected } = generateAdapters([
      { service: 'notes', document: { openapi: '3.1.0', paths } },
    ]);
    expect(rejected.map((route) => route.path)).toEqual([
      '/direct',
      '/nested',
      '/formatted',
      '/nestedFormatted',
    ]);
    const [closed] = adapters;
    expect.assert(closed);
    expect(planRequest(closed, { body: {} })).toMatchObject({
      path: '/closed',
      body: '{}',
    });
    expect(() => planRequest(closed, { body: { args: 1 } })).toThrow();
  });

  test('refuses indistinguishable or partially templated siblings without affecting unrelated routes', () => {
    for (const sibling of ['/notes/{slug}', '/notes/{id}.json']) {
      const paths = {
        ...document.paths,
        [sibling]: { post: { operationId: 'other', deprecated: true } },
        '/status': { get: { operationId: 'status' } },
      };
      const result = generateAdapters([
        { service: 'notes', document: { ...document, paths } },
      ]);
      expect(result.adapters.map((a) => a.path)).toEqual(['/status']);
      expect(result.rejected).toContainEqual(
        expect.objectContaining({
          path: '/notes/{id}',
          reason: 'ambiguous-template',
        })
      );
    }
  });

  test('a pinned template cannot select another route even when its adapter was rejected', () => {
    const base = { service: 'notes', document };
    const [original] = generateAdapters([base]).adapters;
    expect.assert(original);
    const paths = {
      ...document.paths,
      '/notes/recent': { post: { operationId: 'recent' } },
      '/notes/archive': {
        delete: { operationId: 'archive', deprecated: true },
      },
      '/notes/new%20item': { post: { operationId: 'create' } },
      '/notes/%': { post: { operationId: 'invalid' } },
      '/other/draft': { post: { operationId: 'draft' } },
    };
    const { adapters } = generateAdapters([
      { ...base, document: { ...document, paths } },
    ]);
    const [updated] = adapters;
    expect.assert(updated);
    const pins = new Set([adapterDigest(original)]);
    expect(adapterTools(adapters, pins).list()).toEqual([]);
    pins.add(adapterDigest(updated));
    const tools = adapterTools(adapters, pins);
    const body = { text: 'hello' };
    for (const id of ['recent', 'archive', 'new item']) {
      expect(() => tools.plan(updated.name, { path: { id }, body })).toThrow();
    }
    expect(tools.plan(updated.name, { path: { id: 'draft' }, body }).path).toBe(
      '/notes/draft'
    );
  });
  test('nullable never escapes an enum and dialect-specific forms remain explicit', () => {
    const document = {
      openapi: '3.0.3',
      paths: {
        '/items': {
          post: {
            operationId: 'write',
            requestBody: {
              required: true,
              content: {
                'application/json': {
                  schema: { type: 'string', nullable: true, enum: ['ok'] },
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
    expect(planRequest(adapter, { body: 'ok' }).body).toBe('"ok"');
    expect(() => planRequest(adapter, { body: null })).toThrow();
    const modern = generateAdapters([
      { service: 'notes', document: { ...document, openapi: '3.1.0' } },
    ]);
    expect(modern.adapters).toEqual([]);
    expect(modern.rejected).toHaveLength(1);
  });
});
