import { execFileSync } from 'node:child_process';
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import ts from 'typescript6';
import { describe, expect, test } from 'vitest';
import { adapterDigest } from '../scripts/adapter-tools';
import { buildSdk, checkGraph, emit } from '../scripts/graph-check';
import {
  affectedOperations,
  mergeGraphs,
  traceImpact,
} from '../scripts/graph-merge';
import { verify } from '../scripts/graph-snapshot';
import { type GraphSnapshot, GraphStore } from '../scripts/graph-store';
import { rank, requireCompleteTests } from '../scripts/graph-trials';
import { generateAdapters, planRequest } from '../scripts/openapi';

describe('definition merge and impact', () => {
  const base: GraphSnapshot = {
    version: 1,
    operations: { copy: 'entry', duplicate: 'entry', unrelated: 'other' },
    definitions: { entry: 'v1', helper: 'shared', other: 'stable' },
  };
  // The helper and entry are mutually recursive.
  const edges = new Map([
    ['v1', ['helper']],
    ['shared', ['entry']],
    ['updated', ['entry']],
    ['stable', []],
    ['new', ['helper']],
  ]);
  const read = (hash: string) => {
    const calls = edges.get(hash);
    if (!calls) throw new Error('Missing test record');
    return { calls };
  };

  test('merges a shared edit once, including independent alias and method changes', () => {
    const left = {
      ...base,
      operations: { ...base.operations, clone: 'entry' },
      definitions: { ...base.definitions, helper: 'updated' },
    };
    const right = {
      ...base,
      definitions: { ...left.definitions, other: 'new' },
    };
    expect(mergeGraphs(base, left, right, read)).toEqual({
      merged: { ...left, definitions: right.definitions },
      conflicts: [],
    });
    expect(affectedOperations(base, left, read)).toEqual([
      'clone',
      'copy',
      'duplicate',
    ]);
    expect(affectedOperations(left, base, read)).toEqual([
      'clone',
      'copy',
      'duplicate',
    ]);
  });

  test('reports both divergent aliases and an edit against a deletion', () => {
    const left: GraphSnapshot = {
      version: 1,
      operations: { copy: 'other', unrelated: 'other' },
      definitions: { other: 'stable' },
    };
    const right = {
      ...base,
      operations: { ...base.operations, copy: 'helper' },
      definitions: { ...base.definitions, helper: 'updated' },
    };
    expect(mergeGraphs(base, left, right, read)).toMatchObject({
      merged: null,
      conflicts: [
        { scope: 'operation', key: 'copy', left: 'other', right: 'helper' },
        { scope: 'definition', key: 'helper', left: null, right: 'updated' },
      ],
    });
  });

  test('rejects a new alias and an indirect call to a concurrently removed target', () => {
    const removed: GraphSnapshot = {
      version: 1,
      operations: { unrelated: 'other' },
      definitions: { other: 'stable' },
    };
    const added = {
      ...base,
      operations: { ...base.operations, clone: 'entry' },
      definitions: { ...base.definitions, other: 'new' },
    };
    expect(mergeGraphs(base, removed, added, read)).toEqual({
      merged: null,
      conflicts: [
        { kind: 'missing', scope: 'operation', key: 'clone', target: 'entry' },
        {
          kind: 'missing',
          scope: 'definition',
          key: 'other',
          target: 'helper',
        },
      ],
    });
  });

  test('redirecting a name alone leaves old and new peers unchanged', () => {
    const moved = {
      ...base,
      operations: { ...base.operations, duplicate: 'other' },
    };
    expect(affectedOperations(base, moved, read)).toEqual(['duplicate']);
  });
});

describe('static impact trace', () => {
  test('traces an exact route to callers, aliases and linked tests through cycles', ({
    onTestFinished,
  }) => {
    const directory = mkdtempSync(join(tmpdir(), 'sdk-trace-'));
    onTestFinished(() => rmSync(directory, { recursive: true, force: true }));
    const store = new GraphStore(directory);
    const route = 'sample GET /items/{id}';
    const node = {
      source: 'private source',
      calls: [],
      routes: [],
      boundaries: [],
    };
    const graph: GraphSnapshot = {
      version: 1,
      operations: { Read: 'root', Alias: 'root', Other: 'other' },
      definitions: {
        root: store.putDefinition({ ...node, calls: ['middle', 'routeB'] }),
        middle: store.putDefinition({ ...node, calls: ['routeA'] }),
        routeA: store.putDefinition({
          ...node,
          calls: ['root'],
          routes: [route],
          boundaries: ['external()'],
        }),
        routeB: store.putDefinition({ ...node, routes: [route] }),
        other: store.putDefinition({
          ...node,
          routes: ['sample POST /items/{id}'],
        }),
        'tests/root.test.ts': store.putDefinition({
          ...node,
          form: 'test',
          calls: ['root'],
        }),
        'tests/middle.test.ts': store.putDefinition({
          ...node,
          form: 'test',
          calls: ['middle'],
        }),
        'tests/other.test.ts': store.putDefinition({
          ...node,
          form: 'test',
          calls: ['other'],
        }),
      },
    };
    const rev = store.commit(graph, []);
    const snapshot = store.readRevision(rev).graph;
    expect(traceImpact(snapshot, 'route', route, store.readDefinition)).toEqual(
      {
        selector: { kind: 'route', value: route },
        coverage: 'partial',
        status: 'matched',
        matches: ['routeA', 'routeB'],
        affectedDefinitions: ['middle', 'root', 'routeA', 'routeB'],
        operations: [
          { name: 'Alias', chain: ['root', 'routeB'] },
          { name: 'Read', chain: ['root', 'routeB'] },
        ],
        tests: [
          {
            file: 'tests/middle.test.ts',
            chain: ['tests/middle.test.ts', 'middle', 'routeA'],
          },
          {
            file: 'tests/root.test.ts',
            chain: ['tests/root.test.ts', 'root', 'routeB'],
          },
        ],
        boundaryDefinitions: ['routeA'],
      }
    );
    expect(
      traceImpact(snapshot, 'operation', 'Alias', store.readDefinition)
    ).toMatchObject({
      matches: ['root'],
      tests: [
        {
          file: 'tests/middle.test.ts',
          chain: ['tests/middle.test.ts', 'middle', 'routeA', 'root'],
        },
        { file: 'tests/root.test.ts', chain: ['tests/root.test.ts', 'root'] },
      ],
    });
    expect(
      traceImpact(snapshot, 'definition', 'routeB', store.readDefinition)
    ).toMatchObject({
      matches: ['routeB'],
      operations: [{ name: 'Alias' }, { name: 'Read' }],
    });
    expect(
      traceImpact(snapshot, 'route', 'sample GET /items', store.readDefinition)
    ).toMatchObject({
      status: 'not-indexed',
      coverage: 'partial',
      matches: [],
      operations: [],
      tests: [],
    });
    expect(
      traceImpact(snapshot, 'operation', 'toString', store.readDefinition)
    ).toMatchObject({
      status: 'not-indexed',
      operations: [],
    });
  });
});

describe('shared definition store', () => {
  test('measures shared definition payloads between revisions without new objects', ({
    onTestFinished,
  }) => {
    const directory = mkdtempSync(join(tmpdir(), 'sdk-graph-'));
    onTestFinished(() => rmSync(directory, { recursive: true, force: true }));
    const store = new GraphStore(directory);
    const common = { calls: [], routes: [], boundaries: [] };
    const reused = store.putDefinition({ ...common, source: 'shared λ' });
    const old = store.putDefinition({ ...common, source: 'old' });
    const next = store.putDefinition({ ...common, source: 'newer' });
    const previous = store.commit(
      {
        version: 1,
        operations: { read: 'a' },
        definitions: { a: reused, b: reused, c: old },
      },
      []
    );
    const current = store.commit(
      {
        version: 1,
        operations: { read: 'a', alias: 'a' },
        definitions: { a: reused, b: next, c: next },
      },
      [previous]
    );
    const objects = join(directory, 'objects');
    const bytes = (id: string) => readFileSync(join(objects, id)).byteLength;
    const before = readdirSync(objects).sort();
    const report = store.stats(current, previous);
    expect(report).toEqual({
      current: {
        revision: current,
        operations: 2,
        definitionReferences: 3,
        uniqueObjects: 2,
        referenceBytes: bytes(reused) + 2 * bytes(next),
        uniqueBytes: bytes(reused) + bytes(next),
      },
      previous: {
        revision: previous,
        operations: 1,
        definitionReferences: 3,
        uniqueObjects: 2,
        referenceBytes: 2 * bytes(reused) + bytes(old),
        uniqueBytes: bytes(reused) + bytes(old),
      },
      shared: { objects: 1, bytes: bytes(reused) },
      onlyCurrent: { objects: 1, bytes: bytes(next) },
      onlyPrevious: { objects: 1, bytes: bytes(old) },
    });
    expect(store.stats(current)).toEqual({ current: report.current });
    expect(store.stats(current, current)).toMatchObject({
      shared: { objects: 2, bytes: bytes(reused) + bytes(next) },
      onlyCurrent: { objects: 0, bytes: 0 },
      onlyPrevious: { objects: 0, bytes: 0 },
    });
    expect(JSON.stringify(report)).not.toContain('shared λ');
    expect(readdirSync(objects).sort()).toEqual(before);
    writeFileSync(join(objects, old), '{}');
    expect(() => store.stats(current, previous)).toThrow('mismatch');
  });

  test('selects the transitive slice, matches test references, and keeps both parents', ({
    onTestFinished,
  }) => {
    const directory = mkdtempSync(join(tmpdir(), 'sdk-graph-'));
    onTestFinished(() => rmSync(directory, { recursive: true, force: true }));
    const store = new GraphStore(directory);
    const helper = {
      source: 'function helper() { return 1; }',
      calls: [],
      routes: [],
      boundaries: [],
    };
    const old = store.putDefinition(helper);
    const root = store.putDefinition({
      ...helper,
      source: 'function read(){return helper()}',
      calls: ['helper'],
    });
    const test = store.putDefinition({
      ...helper,
      source: 'read()',
      form: 'test',
      calls: ['read'],
    });
    const base: GraphSnapshot = {
      version: 1,
      operations: { read: 'read', second: 'other' },
      definitions: {
        helper: old,
        read: root,
        other: old,
        'read.test.ts': test,
      },
    };
    const start = store.commit(base, []);
    expect(store.commit(base, [start])).toBe(start);
    expect(store.slice(base, 'read')).toMatchObject({
      tests: [{ path: 'read.test.ts', source: 'read()' }],
    });
    expect(Object.keys(store.slice(base, 'read').definitions)).toEqual([
      'read',
      'helper',
    ]);
    expect(checkGraph(store, base, 'read')).toMatchObject({
      compiled: 2,
      hits: 0,
      errors: [],
    });
    const shared = new GraphStore(directory);
    const next = shared.putDefinition({
      ...helper,
      source: 'function helper(){return 2}',
    });
    const left = {
      ...base,
      definitions: { ...base.definitions, helper: next },
    };
    const right = {
      ...base,
      operations: { ...base.operations, alias: 'read' },
    };
    const parents = [
      shared.commit(left, [start]),
      shared.commit(right, [start]),
    ];
    expect(checkGraph(shared, left, 'read')).toMatchObject({
      compiled: 1,
      hits: 1,
      errors: [],
    });
    const { merged } = mergeGraphs(base, left, right, shared.readDefinition);
    expect.assert(merged);
    const result = shared.commit(merged, parents);
    expect(shared.history(result, 'alias').map((rev) => rev.id)).toEqual([
      result,
      ...parents,
      start,
    ]);
    expect(shared.slice(merged, 'alias').definitions.helper?.source).toContain(
      'return 2'
    );
    expect(store.readDefinition(old).source).toContain('return 1');
  });

  test('rejects damaged objects, invalid cache entries and syntax errors', ({
    onTestFinished,
  }) => {
    const directory = mkdtempSync(join(tmpdir(), 'sdk-graph-'));
    onTestFinished(() => rmSync(directory, { recursive: true, force: true }));
    const store = new GraphStore(directory);
    const id = store.putDefinition({
      source: 'function broken( {',
      calls: [],
      routes: [],
      boundaries: [],
    });
    const broken: GraphSnapshot = {
      version: 1,
      definitions: { x: id },
      operations: { entry: 'x' },
    };
    expect(checkGraph(store, broken).errors[0]?.name).toBe('x');
    expect(() => store.readRevision('../outside')).toThrow();
    writeFileSync(join(directory, 'objects', id), '{}');
    expect(() => store.slice(broken, 'entry')).toThrow('mismatch');
    const artifact = emit(directory, 'a.ts', 'export const x:number=1');
    writeFileSync(join(directory, 'emit', artifact.key), '{}');
    expect(() => emit(directory, 'a.ts', 'export const x:number=1')).toThrow();
  });
});

test('graph verification reports a stale test after its last SDK method disappears', ({
  onTestFinished,
}) => {
  const root = mkdtempSync(join(tmpdir(), 'sdk-verify-'));
  onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const store = new GraphStore(root);
  const key = 'src/note.ts#Note.remove';
  const method = store.putDefinition({
    form: 'method',
    source: 'remove() {}',
    calls: [],
    routes: [],
    boundaries: [],
  });
  const source = 'new Note().remove();';
  const linked = store.putDefinition({
    form: 'test',
    source,
    calls: [key],
    routes: [],
    boundaries: [],
  });
  const parent = store.commit(
    {
      version: 1,
      operations: { 'Note.remove': key },
      definitions: {
        [key]: method,
        'src/note.test.ts': linked,
        'src/deleted.test.ts': linked,
      },
    },
    []
  );
  const current = store.commit(
    { version: 1, operations: {}, definitions: {} },
    [parent]
  );

  mkdirSync(join(root, 'src'));
  const note = join(root, 'src/note.ts');
  const remaining = join(root, 'src/note.test.ts');
  writeFileSync(note, 'class Note {}');
  writeFileSync(remaining, source);
  const program = ts.createProgram([note, remaining], {
    noLib: true,
    types: [],
  });
  expect(verify(root, program, store, parent, current)).toMatchObject({
    checked: ['src/note.test.ts', 'src/note.ts'],
    diagnostics: [{ file: 'src/note.test.ts', code: 2339 }],
  });
});

test('build inputs follow the SDK configuration and cache generated modules', ({
  onTestFinished,
}) => {
  const root = mkdtempSync(join(tmpdir(), 'sdk-build-'));
  onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const store = new GraphStore(join(root, 'store'));
  mkdirSync(join(root, 'src/coverage'), { recursive: true });
  mkdirSync(join(root, 'generated'));
  writeFileSync(
    join(root, 'tsconfig.json'),
    JSON.stringify({
      include: ['src/**/*.ts', 'generated/**/*.ts'],
      exclude: ['src/coverage/**', 'src/excluded.ts'],
    })
  );
  writeFileSync(
    join(root, 'tsconfig.build.json'),
    JSON.stringify({ extends: './tsconfig.json' })
  );
  writeFileSync(join(root, 'src/main.ts'), 'export const result = 1;');
  writeFileSync(join(root, 'generated/api.ts'), 'export const version = 1;');
  writeFileSync(
    join(root, 'src/coverage/check.ts'),
    'export const invalid = ;'
  );
  writeFileSync(join(root, 'src/excluded.ts'), 'export const invalid = ;');
  writeFileSync(join(root, 'src/main.test.ts'), 'export const invalid = ;');
  writeFileSync(
    join(root, 'src/globals.d.ts'),
    'declare const setting: string;'
  );

  const first = buildSdk(store, root);
  expect(first.outputs.map(({ name }) => name)).toEqual([
    'generated/api.ts',
    'src/main.ts',
  ]);
  expect(first).toMatchObject({ modules: 2, hits: 0, compiled: 2 });
  expect(buildSdk(store, root)).toMatchObject({ hits: 2, compiled: 0 });

  writeFileSync(join(root, 'generated/api.ts'), 'export const version = 2;');
  expect(buildSdk(store, root)).toMatchObject({ hits: 1, compiled: 1 });
});

test('cost comparison refuses missing test evidence and helper-only coverage', ({
  onTestFinished,
}) => {
  const dir = mkdtempSync(join(tmpdir(), 'sdk-trials-'));
  onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
  const store = new GraphStore(dir);
  const create = (source: string, linked: string, target = 'read') => {
    const common = { routes: [], boundaries: [], calls: [] };
    const root = store.putDefinition({ ...common, source, calls: ['helper'] });
    const helper = store.putDefinition({ ...common, source: 'helper' });
    const spec = store.putDefinition({
      ...common,
      form: 'test',
      source: linked,
      calls: [target],
    });
    return store.commit(
      {
        version: 1,
        operations: { read: 'read' },
        definitions: { read: root, helper, 'tests/read.test.ts': spec },
      },
      []
    );
  };
  const first = create('a', 'read()');
  const second = create('b', 'read()');
  const indirect = create('c', 'helper()', 'helper');
  const compare = (revision: string) =>
    rank(store, {
      operation: 'read',
      workload: 'sample',
      unit: 'ns',
      cases: [
        { revision, samples: [1, 2] },
        { revision: second, samples: [1] },
      ],
    });
  expect(() => compare(first)).toThrow(/ENOENT/);
  expect(() => compare(indirect)).toThrow('No tests linked directly');
});

test('a successful Bun report with nested describe groups supports comparison', ({
  onTestFinished,
}) => {
  const root = mkdtempSync(join(tmpdir(), 'sdk-junit-'));
  onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, 'tests'));
  writeFileSync(
    join(root, 'tests/read.test.ts'),
    `import { describe, expect, test } from 'bun:test';
describe('read', () => {
  test('first', () => expect(1).toBe(1));
  describe('nested', () => {
    test('second', () => expect(2).toBe(2));
  });
});
describe('other', () => {
  test('third', () => expect(3).toBe(3));
});`
  );
  const output = join(root, 'result.xml');
  execFileSync(
    'bun',
    [
      'test',
      './tests/read.test.ts',
      '--reporter',
      'junit',
      '--reporter-outfile',
      output,
    ],
    { cwd: root, stdio: 'pipe' }
  );
  expect(() =>
    requireCompleteTests(readFileSync(output, 'utf8'), ['tests/read.test.ts'])
  ).not.toThrow();
});

test('a skipped or missing linked suite cannot support a cost comparison', () => {
  const file = 'tests/read.test.ts';
  const report =
    '<testsuites><testsuite file="tests/read.test.ts" tests="2" failures="0" skipped="0"></testsuite></testsuites>';
  expect(() => requireCompleteTests(report, [file])).not.toThrow();
  expect(() =>
    requireCompleteTests(report.replace('skipped="0"', 'skipped="1"'), [file])
  ).toThrow();
  expect(() =>
    requireCompleteTests(report, [file, 'tests/edit.test.ts'])
  ).toThrow();
  expect(() => requireCompleteTests(report + report, [file])).toThrow();
  expect(() =>
    requireCompleteTests(report.replace('tests="2"', 'tests="0"'), [file])
  ).toThrow();
  expect(() =>
    requireCompleteTests(report.replace('</testsuite>', ''), [file])
  ).toThrow();
});

describe('OpenAPI adapter plain-JSON and schema normalization', () => {
  test('planRequest rejects non-JSON JS inputs before composed validation or serialization', () => {
    const { adapters, rejected } = generateAdapters([
      {
        service: 'notes',
        document: {
          openapi: '3.1.0',
          paths: {
            '/exclusive': {
              post: {
                operationId: 'exclusive',
                requestBody: {
                  required: true,
                  content: {
                    'application/json': {
                      schema: {
                        oneOf: [
                          {
                            type: 'object',
                            additionalProperties: false,
                            required: ['a'],
                            properties: { a: { type: 'string' } },
                          },
                          {
                            type: 'object',
                            required: ['a'],
                            properties: {
                              a: { type: 'string' },
                              c: { type: 'integer' },
                            },
                          },
                        ],
                      },
                    },
                  },
                },
              },
            },
            '/required': {
              post: {
                operationId: 'required_cross_branch',
                requestBody: {
                  required: true,
                  content: {
                    'application/json': {
                      schema: {
                        allOf: [
                          {
                            type: 'object',
                            properties: {
                              a: { type: 'string' },
                              b: { type: 'string' },
                            },
                          },
                          { type: 'object', required: ['b'] },
                        ],
                      },
                    },
                  },
                },
              },
            },
          },
        },
      },
    ]);
    expect(rejected).toEqual([]);
    const [exclusive, requiredCross] = adapters;
    expect.assert(exclusive && requiredCross);

    expect(planRequest(exclusive, { body: { a: 'hi', c: 1 } }).body).toBe(
      '{"a":"hi","c":1}'
    );
    expect(() => planRequest(exclusive, { body: { a: 'hi' } })).toThrow(
      'Invalid adapter input'
    );
    expect(() =>
      planRequest(exclusive, { body: { a: 'hi', c: undefined } })
    ).toThrow('Invalid adapter input');

    class PayloadWithToJson {
      a = 'hi';
      c = 1;
      toJSON() {
        return { bypassed: true };
      }
    }
    expect(() =>
      planRequest(exclusive, { body: new PayloadWithToJson() })
    ).toThrow('Invalid adapter input');
    expect(() =>
      planRequest(exclusive, { body: { a: 'hi', c: Number.NaN } })
    ).toThrow('Invalid adapter input');

    expect(
      planRequest(requiredCross, { body: { a: 'hi', b: 'ok' } }).body
    ).toBe('{"a":"hi","b":"ok"}');
    expect(() =>
      planRequest(requiredCross, { body: { a: 'hi', b: undefined } })
    ).toThrow('Invalid adapter input');
  });

  test('handles composition-only and required $ref siblings and canonicalizes required ordering', () => {
    const makeDoc = (requiredOrder: string[]) => ({
      openapi: '3.1.0',
      components: {
        schemas: {
          BaseObj: {
            type: 'object',
            properties: {
              first: { type: 'string' },
              second: { type: 'integer' },
            },
          },
          Tags: {
            type: 'array',
            items: { type: 'string' },
          },
        },
      },
      paths: {
        '/composed-ref': {
          post: {
            operationId: 'composed_ref',
            requestBody: {
              required: true,
              content: {
                'application/json': {
                  schema: {
                    $ref: '#/components/schemas/BaseObj',
                    oneOf: [
                      {
                        type: 'object',
                        required: ['first'],
                        properties: { first: { type: 'string', minLength: 2 } },
                      },
                      {
                        type: 'object',
                        required: ['second'],
                        properties: { second: { type: 'integer', minimum: 1 } },
                      },
                    ],
                  },
                },
              },
            },
          },
        },
        '/array-ref': {
          post: {
            operationId: 'array_ref',
            requestBody: {
              required: true,
              content: {
                'application/json': {
                  schema: {
                    $ref: '#/components/schemas/Tags',
                    allOf: [
                      {
                        type: 'array',
                        items: { type: 'string', minLength: 2 },
                      },
                    ],
                  },
                },
              },
            },
          },
        },
        '/required-ref': {
          post: {
            operationId: 'required_ref',
            requestBody: {
              required: true,
              content: {
                'application/json': {
                  schema: {
                    $ref: '#/components/schemas/BaseObj',
                    required: ['first', 'second'],
                  },
                },
              },
            },
          },
        },
        '/canonical-required': {
          post: {
            operationId: 'canonical_required',
            requestBody: {
              required: true,
              content: {
                'application/json': {
                  schema: {
                    type: 'object',
                    properties: {
                      first: { type: 'string' },
                      second: { type: 'integer' },
                    },
                    required: requiredOrder,
                  },
                },
              },
            },
          },
        },
      },
    });

    const forward = generateAdapters([
      { service: 'notes', document: makeDoc(['first', 'second']) },
    ]);
    const reversed = generateAdapters([
      { service: 'notes', document: makeDoc(['second', 'first']) },
    ]);
    expect(forward.rejected).toEqual([]);
    expect(reversed.rejected).toEqual([]);

    const [composedRef, arrayRef, requiredRef, forwardReq] = forward.adapters;
    const [, , , reversedReq] = reversed.adapters;
    expect.assert(
      composedRef && arrayRef && requiredRef && forwardReq && reversedReq
    );

    expect(planRequest(composedRef, { body: { first: 'ok' } }).body).toBe(
      '{"first":"ok"}'
    );
    expect(() =>
      planRequest(composedRef, { body: { first: 'ok', second: 2 } })
    ).toThrow('Invalid adapter input');

    expect(planRequest(arrayRef, { body: ['ab', 'cd'] }).body).toBe(
      '["ab","cd"]'
    );
    expect(() => planRequest(arrayRef, { body: ['a'] })).toThrow(
      'Invalid adapter input'
    );

    expect(
      planRequest(requiredRef, { body: { first: 'a', second: 1 } }).body
    ).toBe('{"first":"a","second":1}');
    expect(() => planRequest(requiredRef, { body: { first: 'a' } })).toThrow(
      'Invalid adapter input'
    );

    expect(adapterDigest(forwardReq)).toBe(adapterDigest(reversedReq));
    expect(forwardReq.inputSchema).toEqual(reversedReq.inputSchema);
  });
});
