import { execFileSync, spawnSync } from 'node:child_process';
import {
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve, sep } from 'node:path';
import { parseArgs } from 'node:util';
import {
  impact,
  traceImpact,
} from '../../packages/sdk-mcp/scripts/graph-merge.ts';
import {
  GraphStore,
  hash,
} from '../../packages/sdk-mcp/scripts/graph-store.ts';
import { extract } from './extract.mjs';
import { createTypeScriptProject } from './typescript.mjs';

const usage =
  'snapshot STORE [--previous REV] [--sdk SDK_REV] [--path PREFIX] [--bridges FILE] | find STORE REV QUERY | show|trace STORE REV KEY | slice|history STORE REV ROOT | diff STORE BEFORE AFTER | patch STORE REV KEY HASH < replacement';
const utf8 = new TextDecoder('utf8', { fatal: true, ignoreBOM: true });

function tracked(root, configs) {
  const listing = execFileSync('git', ['ls-files', '--stage', '-z'], {
    cwd: root,
    maxBuffer: 128 * 1024 * 1024,
  });
  const files = new Set();
  for (const entry of utf8.decode(listing).split('\0')) {
    const tab = entry.indexOf('\t');
    if (!/^100(644|755) \w+ 0$/.test(entry.slice(0, tab))) continue;
    const file = entry.slice(tab + 1);
    if (/(^|\/)tsconfig[^/]*\.json$/.test(file)) configs?.add(file);
    if (/\.(?:rs|sql|[cm]?ts|tsx)$/.test(file) && !file.endsWith('.d.ts'))
      files.add(file);
  }
  return files;
}

function source(root, file) {
  const path = join(root, file);
  if (
    !path.startsWith(root + sep) ||
    path !== realpathSync(path) ||
    !statSync(path).isFile()
  )
    throw new Error('unsafe source path');
  const text = utf8.decode(readFileSync(path));
  if (text.includes('\0')) throw new Error('binary source');
  return text;
}

// A reviewed mapping can join a client and a server without guessing based
// on the method name. Force review again if either endpoint's source changes.
function connect(store, definitions, file) {
  const records = JSON.parse(readFileSync(file, 'utf8'));
  if (!Array.isArray(records)) throw new Error('expected an array of bridges');
  for (const { from, to, fromHash, toHash } of records) {
    if (!definitions.has(from) || !definitions.has(to) || from === to)
      throw new Error('missing or invalid bridge endpoint');
    const caller = store.readDefinition(definitions.get(from));
    const target = store.readDefinition(definitions.get(to));
    if (hash(caller.source) !== fromHash || hash(target.source) !== toHash)
      throw new Error('stale bridge endpoint');
    if (caller.calls.includes(to)) throw new Error('duplicate bridge');
    caller.calls.push(to);
    caller.calls.sort();
    caller.boundaries.push(`declared:${to}`);
    caller.boundaries.sort();
    definitions.set(from, store.putDefinition(caller));
  }
  return records.length;
}

function scan(store, root, { previous, sdk, path, bridges }) {
  const sdkGraph = sdk ? store.readRevision(sdk).graph : null;
  const definitions = new Map(Object.entries(sdkGraph?.definitions ?? {}));
  const operations = new Map(Object.entries(sdkGraph?.operations ?? {}));
  const symbols = new Map();
  const ambiguous = new Set();
  const items = new Map();
  const issues = [];
  const files = new Map();
  let withoutDefinitions = 0;

  // Bind only unambiguous labels. Show unresolved references in boundaries so
  // an absent edge cannot be mistaken for a complete dependency analysis.
  function bind(symbol, key) {
    if (symbols.has(symbol) && symbols.get(symbol) !== key)
      symbols.set(symbol, null);
    else symbols.set(symbol, key);
  }
  for (const [op, key] of operations) bind(`sdk:${op}`, key);
  const configs = new Set();
  const sources = tracked(root, configs);
  const project = createTypeScriptProject(root, sources, configs);
  for (const file of sources) {
    if (path && !file.startsWith(path)) continue;
    if (sdkGraph && file.startsWith('packages/sdk/')) continue;
    let text;
    let found;
    try {
      text = source(root, file);
      found = extract(file, text, project);
    } catch (e) {
      issues.push({ file, problem: e.code ?? e.message });
      continue;
    }
    files.set(file, hash(text));
    if (!found.length) withoutDefinitions++;
    for (const d of found) {
      if (items.has(d.key)) ambiguous.add(d.key);
      items.set(d.key, d);
      for (const symbol of d.symbols ?? []) bind(symbol, d.key);
      if (['view', 'table'].includes(d.kind)) {
        bind(`relation:${d.name}`, d.key);
        if (d.name.startsWith('public.'))
          bind(`relation:${d.name.slice(7)}`, d.key);
      } else {
        bind(`${file}:${d.name}`, d.key);
        if (d.isDefault) bind(`${file}:default`, d.key);
      }
    }
  }
  if (!files.size)
    throw new Error('no tracked source files parsed for this scope');
  for (const key of ambiguous) {
    issues.push({ key, problem: 'duplicate declaration' });
    items.delete(key);
  }
  project.link(items.values());
  project.modules.clear();
  const count = items.size;
  let lastFile;
  let contents;
  let links = 0;
  let unresolved = 0;
  // Keep no complete repository source buffer in memory across the two passes.
  for (const d of items.values()) {
    if (lastFile !== d.file) {
      contents = source(root, d.file);
      if (hash(contents) !== files.get(d.file))
        throw new Error(`checkout changed while indexing ${d.file}`);
      lastFile = d.file;
    }
    const edges = new Set();
    for (const names of d.references) {
      const matches = names
        .filter((name) => symbols.has(name))
        .map((name) => symbols.get(name));
      if (matches.length === 1 && matches[0] && !ambiguous.has(matches[0])) {
        edges.add(matches[0]);
      } else {
        d.unknown.add(
          (matches.length ? 'ambiguous:' : 'unresolved:') + names[0]
        );
      }
    }
    links += edges.size;
    unresolved += d.unknown.size;
    if (definitions.has(d.key) || operations.has(d.key))
      throw new Error('SDK label collision');
    definitions.set(
      d.key,
      store.putDefinition({
        source: contents.slice(d.start, d.end),
        calls: [...edges].sort(),
        routes: [],
        boundaries: [...d.unknown].sort(),
      })
    );
    operations.set(d.key, d.key);
    items.delete(d.key);
  }
  // The SDK validates and canonicalizes the whole revision. Release the
  // extraction tables before it materializes those additional copies.
  symbols.clear();
  Bun.gc(true);
  const declared = bridges ? connect(store, definitions, bridges) : 0;
  const id = store.commit(
    {
      version: 1,
      definitions: Object.fromEntries(definitions),
      operations: Object.fromEntries(operations),
    },
    previous ? [previous] : []
  );
  return {
    id,
    coverage: 'partial',
    sdk: sdk ?? null,
    files: files.size,
    withoutDefinitions,
    definitions: count,
    links: links + declared,
    declared,
    unresolved,
    issues,
  };
}

function select(store, graph, key) {
  if (!Object.hasOwn(graph.definitions, key))
    throw new Error('definition missing');
  const id = graph.definitions[key];
  const record = store.readDefinition(id);
  return { key, hash: id, sourceHash: hash(record.source), ...record };
}

function preview(store, root, graph, key, expected) {
  const stored = select(store, graph, key);
  if (stored.hash !== expected) throw new Error('unexpected definition hash');
  const file = key.split('#')[0];
  if (
    !/^[\w./-]+\.(rs|[cm]?ts|tsx)$/.test(file) ||
    file.endsWith('.d.ts') ||
    file.split('/').includes('migrations') ||
    !tracked(root).has(file)
  ) {
    throw new Error(
      'only tracked Rust or TypeScript source is eligible for a patch'
    );
  }
  const before = source(root, file);
  const matches = extract(file, before).filter((d) => d.key === key);
  if (matches.length !== 1) throw new Error('definition missing or ambiguous');
  const [old] = matches;
  if (old.unsafePatch) throw new Error('unsafe declaration span');
  if (before.slice(old.start, old.end) !== stored.source)
    throw new Error('definition changed since snapshot');

  const next = utf8.decode(readFileSync(0)).replace(/\r?\n$/, '');
  if (next.includes('\0') || next === stored.source)
    throw new Error('invalid or unchanged replacement');
  const after = before.slice(0, old.start) + next + before.slice(old.end);
  const changed = extract(file, after).filter((d) => d.key === key);
  if (
    changed.length !== 1 ||
    changed[0].unsafePatch ||
    changed[0].start !== old.start ||
    changed[0].end !== old.start + next.length
  ) {
    throw new Error(
      'replacement must preserve a single declaration of the same identity'
    );
  }
  const dir = mkdtempSync(join(tmpdir(), 'definition-preview-'));
  try {
    const a = join(dir, 'before');
    const b = join(dir, 'after');
    writeFileSync(a, before, { mode: 0o600 });
    writeFileSync(b, after, { mode: 0o600 });
    const diff = spawnSync(
      'diff',
      ['-u', '-L', `a/${file}`, '-L', `b/${file}`, a, b],
      {
        encoding: 'utf8',
        maxBuffer: 16 * 1024 * 1024,
      }
    );
    if (diff.status !== 1 || !diff.stdout)
      throw new Error('could not create unified diff');
    execFileSync('git', ['apply', '--check', '-'], {
      cwd: root,
      input: diff.stdout,
      stdio: ['pipe', 'ignore', 'pipe'],
    });
    return diff.stdout;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

function main() {
  const [command, directory, ...args] = process.argv.slice(2);
  if (!directory) throw new Error(usage);
  const root = realpathSync(
    execFileSync('git', ['rev-parse', '--show-toplevel'], {
      encoding: 'utf8',
    }).trim()
  );
  const dir = realpathSync(resolve(directory));
  const info = statSync(dir);
  if (
    !info.isDirectory() ||
    dir === root ||
    dir.startsWith(root + sep) ||
    info.mode & 0o077
  ) {
    throw new Error('use an existing private directory outside the checkout');
  }
  const store = new GraphStore(dir);
  if (command === 'snapshot') {
    const { values } = parseArgs({
      args,
      options: {
        previous: { type: 'string' },
        sdk: { type: 'string' },
        path: { type: 'string' },
        bridges: { type: 'string' },
      },
    });
    return scan(store, root, values);
  }
  const [rev, value, expected] = args;
  if (args.length !== (command === 'patch' ? 3 : 2)) throw new Error(usage);
  const graph = store.readRevision(rev).graph;
  switch (command) {
    case 'find':
      return Object.entries(graph.definitions)
        .filter(([label]) => label.includes(value))
        .map(([key, hash]) => ({ key, hash }));
    case 'show':
      return select(store, graph, value);
    case 'slice':
      return { coverage: 'partial', ...store.slice(graph, value) };
    case 'trace': {
      const report = traceImpact(
        graph,
        'definition',
        value,
        store.readDefinition
      );
      if (report.status !== 'matched') process.exitCode = 1;
      return report;
    }
    case 'history':
      return store.history(rev, value);
    case 'diff':
      return {
        coverage: 'partial',
        affected: impact(
          graph,
          store.readRevision(value).graph,
          store.readDefinition
        ),
      };
    case 'patch':
      return preview(store, root, graph, value, expected);
    default:
      throw new Error(usage);
  }
}

try {
  const output = main();
  process.stdout.write(
    typeof output === 'string' ? output : `${JSON.stringify(output, null, 2)}\n`
  );
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
