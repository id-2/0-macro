import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import ts from 'typescript6';
import { describe, expect, test } from 'vitest';
import { checkGraph, emit } from '../scripts/graph-check';
import { affectedOperations, mergeGraphs } from '../scripts/graph-merge';
import { verify } from '../scripts/graph-snapshot';
import { type GraphSnapshot, GraphStore } from '../scripts/graph-store';
import { rank, requireCompleteTests } from '../scripts/graph-trials';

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

describe('shared definition store', () => {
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

test('a skipped or missing linked suite cannot support a cost comparison', () => {
  const file = 'tests/read.test.ts';
  const report =
    '<testsuite file="tests/read.test.ts" tests="2" failures="0" skipped="0">';
  expect(() => requireCompleteTests(report, [file])).not.toThrow();
  expect(() =>
    requireCompleteTests(report.replace('skipped="0"', 'skipped="1"'), [file])
  ).toThrow();
  expect(() =>
    requireCompleteTests(report, [file, 'tests/edit.test.ts'])
  ).toThrow();
});
