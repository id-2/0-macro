import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { affectedOperations, mergeGraphs, traceImpact } from './graph-merge';
import { GraphStore } from './graph-store';

const usage =
  'Expected snapshot STORE [PARENT], verify STORE BEFORE, get|history|test STORE REV OP, rank STORE FILE, stats STORE REV [PREVIOUS], check STORE REV [OP], diff STORE BEFORE AFTER, trace STORE REV route|operation|definition VALUE, merge STORE BASE LEFT RIGHT, or build STORE';

async function run() {
  const [command, dir, first, second, third, ...rest] = process.argv.slice(2);
  if (!dir || rest.length) throw new Error(usage);
  if (command === 'verify' && (!first || second !== undefined))
    throw new Error(usage);
  if (command === 'snapshot' || command === 'verify') {
    // Share the SDK compiler's single program and resolved symbol graph.
    await import('./generate');
    return;
  }
  const store = new GraphStore(dir);
  if (command === 'build' && first === undefined) {
    const { buildSdk } = await import('./graph-check');
    return buildSdk(
      store,
      fileURLToPath(new URL('../../sdk/', import.meta.url))
    );
  }
  if (!first) throw new Error(usage);
  if (command === 'stats' && third === undefined)
    return store.stats(first, second);
  if (command === 'rank' && second === undefined) {
    const { rank } = await import('./graph-trials');
    return rank(store, JSON.parse(readFileSync(first, 'utf8')));
  }
  if (command === 'test' && second && third === undefined) {
    const { testCheckout } = await import('./graph-trials');
    return testCheckout(store, first, second);
  }
  return compare(store, command, first, second, third);
}

async function compare(
  store: GraphStore,
  command: string | undefined,
  first: string,
  second?: string,
  third?: string
) {
  const before = store.readRevision(first).graph;
  if (command === 'check' && third === undefined) {
    const { checkGraph } = await import('./graph-check');
    const result = checkGraph(store, before, second);
    if (result.errors.length) process.exitCode = 1;
    return result;
  }
  if (!second) throw new Error(usage);
  if (
    command === 'trace' &&
    third &&
    (second === 'route' || second === 'operation' || second === 'definition')
  ) {
    const trace = traceImpact(before, second, third, store.readDefinition);
    if (trace.status === 'not-indexed') process.exitCode = 1;
    return trace;
  }
  if (command === 'get' && third === undefined)
    return {
      ...store.slice(before, second),
      history: store.history(first, second),
    };
  if (command === 'history' && third === undefined)
    return store.history(first, second);
  if (command === 'diff' && third === undefined) {
    const after = store.readRevision(second).graph;
    return {
      affected: affectedOperations(before, after, store.readDefinition),
    };
  }
  if (command === 'merge' && third) {
    const left = store.readRevision(second).graph;
    const right = store.readRevision(third).graph;
    const { merged, conflicts } = mergeGraphs(
      before,
      left,
      right,
      store.readDefinition
    );
    if (!merged) {
      process.exitCode = 1;
      return { conflicts };
    }
    const id = store.commit(merged, [second, third]);
    return {
      id,
      affected: affectedOperations(before, merged, store.readDefinition),
    };
  }
  throw new Error(usage);
}

if (import.meta.main) {
  const result = await run();
  if (result !== undefined)
    await Bun.write(Bun.stdout, JSON.stringify(result, null, 2) + '\n');
}
