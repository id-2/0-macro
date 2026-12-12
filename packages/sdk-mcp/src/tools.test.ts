import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, test } from 'vitest';
import { z } from 'zod';
import { compareEffects, snapshot } from '../scripts/effect-report';
import { describeOperation, preview } from '../scripts/effects';
import { hostData, hostRequirements } from '../scripts/host-data';
import { httpRoutes } from '../scripts/routes';
import { rustEvidence } from '../scripts/rust-evidence';
import { catalog } from './generated/catalog';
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
      'Task.setPriority',
      'Task.setStatus',
      'Task.startTimer',
      'tasks.create',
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
      expect(preview(op, { accessLevel: 'view' }).kind).toBe(
        'access.setDirect'
      );
      expect(() => preview(op, { accessLevel: null })).toThrow();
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
            rust: z.object({ access: strings }).nullable(),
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
