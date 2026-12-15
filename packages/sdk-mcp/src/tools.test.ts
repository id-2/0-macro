import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { describe, expect, test } from 'vitest';
import { z } from 'zod';
import { hostData } from '../scripts/host-data';
import { httpRoutes } from '../scripts/routes';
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
