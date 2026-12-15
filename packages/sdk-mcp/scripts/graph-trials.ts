import { execFileSync } from 'node:child_process';
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { z } from 'zod';
import { type GraphStore, hash, publish } from './graph-store';

function suite(store: GraphStore, revision: string, name: string) {
  const { graph } = store.readRevision(revision);
  const { root, tests, definitions } = store.slice(graph, name);
  if (!tests.length) throw new Error('No linked SDK tests');
  const direct = tests.filter(({ path }) => {
    const id = graph.definitions[path];
    return id && store.readDefinition(id).calls.includes(root);
  });
  const fingerprint = hash(JSON.stringify(tests));
  const implementation = hash(JSON.stringify([root, definitions]));
  const record = {
    runner: process.versions.bun ?? process.version,
    revision,
    name,
    implementation,
    fingerprint,
    direct: direct.length,
  };
  const text = JSON.stringify(record);
  const receipt = join(store.directory, 'trials', hash(text));
  return { record, tests, text, receipt };
}

// Execute only explicitly requested tests in a trusted working tree. Never
// materialize stored source or execute a file supplied by a snapshot.
export function testCheckout(
  store: GraphStore,
  revision: string,
  name: string
) {
  const { record, tests, receipt, text } = suite(store, revision, name);
  const script = fileURLToPath(new URL('graph.ts', import.meta.url));
  const output = execFileSync(
    process.execPath,
    [script, 'snapshot', store.directory, revision],
    { encoding: 'utf8' }
  );
  if (z.object({ id: z.string() }).parse(JSON.parse(output)).id !== revision)
    throw new Error('SDK checkout does not match revision');
  const cwd = realpathSync(
    fileURLToPath(new URL('../../sdk/', import.meta.url))
  );
  const paths = tests.map(({ path, source }) => {
    const file = join(cwd, path);
    if (
      !/^(src|tests)\/(?:[\w.-]+\/)*[\w.-]+\.test\.ts$/.test(path) ||
      path.split('/').includes('..') ||
      realpathSync(file) !== file ||
      readFileSync(file, 'utf8') !== source
    )
      throw new Error('Unexpected SDK test path or source');
    return './' + path;
  });
  const results = mkdtempSync(join(tmpdir(), 'sdk-run-'));
  try {
    const report = join(results, 'result.xml');
    execFileSync(
      process.execPath,
      ['test', '--reporter', 'junit', '--reporter-outfile', report, ...paths],
      {
        cwd,
        stdio: ['ignore', 2, 2],
      }
    );
    requireCompleteTests(
      readFileSync(report, 'utf8'),
      tests.map(({ path }) => path)
    );
  } finally {
    rmSync(results, { recursive: true, force: true });
  }
  mkdirSync(join(store.directory, 'trials'), { recursive: true, mode: 0o700 });
  publish(receipt, text);
  return { ...record, tests: paths };
}

// Bun nests describe groups inside each file's JUnit suite. Validate their
// results while counting the enclosing file once. Every linked file must
// report tests without failures or skips, and the report must be complete.
export function requireCompleteTests(report: string, paths: string[]) {
  if (!report.trimEnd().endsWith('</testsuites>'))
    throw new Error('Incomplete SDK test report');
  const remaining = new Set(paths);
  const suites: string[] = [];
  for (const [tag, closing] of report.matchAll(/<(\/?)testsuite\b[^>]*>/g)) {
    if (closing) {
      if (!suites.pop()) throw new Error('Incomplete SDK test report');
      continue;
    }
    const file = /\sfile="([^"]+)"/.exec(tag)?.[1];
    const nested = suites.length > 0;
    const tests = Number(/\stests="(\d+)"/.exec(tag)?.[1]);
    if (
      !file ||
      !Number.isSafeInteger(tests) ||
      tests < (nested ? 0 : 1) ||
      (nested ? file !== suites[0] : !remaining.delete(file)) ||
      !/\sskipped="0"/.test(tag) ||
      !/\sfailures="0"/.test(tag) ||
      /\serrors="(?!0")/.test(tag)
    )
      throw new Error('Incomplete SDK tests');
    if (!tag.endsWith('/>')) suites.push(file);
  }
  if (suites.length) throw new Error('Incomplete SDK test report');
  if (remaining.size) throw new Error('Missing SDK test results');
}

const trials = z.strictObject({
  operation: z.string().min(1),
  workload: z.string().min(1),
  unit: z.string().min(1),
  cases: z
    .array(
      z.strictObject({
        revision: z.hash('sha256'),
        samples: z.array(z.number().nonnegative()).min(1),
      })
    )
    .min(2),
});

function median(samples: number[]) {
  const sorted = [...samples].sort((a, b) => a - b);
  const left = sorted[Math.floor((sorted.length - 1) / 2)];
  const right = sorted[Math.floor(sorted.length / 2)];
  if (left === undefined || right === undefined)
    throw new Error('Empty sample');
  return left + (right - left) / 2;
}

/** Costs come from one trusted benchmark, never from the duration of the tests. */
export function rank(store: GraphStore, input: unknown) {
  const { operation, workload, unit, cases } = trials.parse(input);
  const seen = new Set<string>();
  let fingerprint: string | undefined;
  const ranked = cases
    .map(({ revision, samples }) => {
      const { record, receipt, text } = suite(store, revision, operation);
      if (!record.direct)
        throw new Error('No tests linked directly to operation');
      if (fingerprint !== undefined && record.fingerprint !== fingerprint)
        throw new Error('Different test suites');
      if (seen.has(record.implementation))
        throw new Error('Duplicate implementation');
      if (readFileSync(receipt, 'utf8') !== text)
        throw new Error('Invalid test record');
      fingerprint = record.fingerprint;
      seen.add(record.implementation);
      return {
        revision,
        implementation: record.implementation,
        median: median(samples),
        count: samples.length,
      };
    })
    .sort((a, b) => a.median - b.median);
  return { operation, workload, unit, fingerprint, ranked };
}
