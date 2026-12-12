import { relative, sep } from 'node:path';
import ts from 'typescript6';
import type { capabilityIndex } from './capabilities';
import { impact } from './graph-merge';
import { GraphStore } from './graph-store';

// Stable across unrelated line movement. Refuse ambiguous lexical names
// instead of merging distinct functions under one label.
function label(node: ts.Node, path: string) {
  const names: string[] = [];
  for (
    let current: ts.Node | undefined = node;
    current;
    current = current.parent
  ) {
    if (
      ts.isClassDeclaration(current) ||
      ts.isFunctionDeclaration(current) ||
      ts.isMethodDeclaration(current) ||
      ts.isVariableDeclaration(current) ||
      ts.isPropertyAssignment(current) ||
      ts.isFunctionExpression(current)
    ) {
      if (current.name) names.push(current.name.getText());
    }
  }
  if (!names.length) throw new Error('Unnamed definition in ' + path);
  return path + '#' + names.reverse().join('.');
}

export function snapshot(
  sdkRoot: string,
  program: ts.Program,
  index: ReturnType<typeof capabilityIndex>,
  symbols: Map<string, ts.Node>,
  args: string[]
) {
  const [dir, parent] = args;
  if (!dir || args.length > 2)
    throw new Error('Expected snapshot STORE [PARENT]');
  const store = new GraphStore(dir);
  const records = new Map<string, string>();
  const names = new Map<ts.Node, string>();
  const byId = new Map<string, string>();
  for (const [id, node] of symbols) {
    const entry = index.definitions[id];
    if (!entry) throw new Error('Missing SDK definition ' + id);
    const key = label(node, entry.file);
    names.set(node, key);
    byId.set(id, key);
  }
  function keyOf(id: string) {
    const key = byId.get(id);
    if (!key) throw new Error('Missing definition ' + id);
    return key;
  }
  for (const [id, node] of symbols) {
    const entry = index.definitions[id];
    if (!entry?.source) throw new Error('Missing SDK source ' + id);
    const key = keyOf(id);
    if (records.has(key)) throw new Error('Ambiguous definition ' + key);
    records.set(
      key,
      store.putDefinition({
        source: entry.source,
        form: ts.isMethodDeclaration(node)
          ? 'method'
          : ts.isFunctionDeclaration(node)
            ? 'function'
            : 'expression',
        calls: entry.calls.map(keyOf),
        routes: entry.requests.map((r) => r.key),
        boundaries: entry.boundaries.map((b) => b.expression),
      })
    );
  }

  const checker = program.getTypeChecker();
  let tests = 0;
  for (const file of program.getSourceFiles()) {
    const path = relative(sdkRoot, file.fileName).split(sep).join('/');
    if (!/^(src|tests)\/.*\.test\.ts$/.test(path)) continue;
    const calls = new Set<string>();
    function inspect(node: ts.Node) {
      if (ts.isCallExpression(node)) {
        const target = checker.getResolvedSignature(node)?.declaration;
        const key = target && names.get(target);
        if (key) calls.add(key);
      }
      ts.forEachChild(node, inspect);
    }
    inspect(file);
    if (!calls.size) continue;
    records.set(
      path,
      store.putDefinition({
        form: 'test',
        source: file.text,
        calls: [...calls].sort(),
        routes: [],
        boundaries: [],
      })
    );
    tests++;
  }
  const operations = Object.fromEntries(
    index.operations.map((op) => [op.name, keyOf(op.definition)])
  );
  const id = store.commit(
    { version: 1, operations, definitions: Object.fromEntries(records) },
    parent ? [parent] : []
  );
  if (process.argv[2] === 'verify' && parent) {
    const result = verify(sdkRoot, program, store, parent, id);
    if (result.diagnostics.length) process.exitCode = 1;
    return result;
  }
  return {
    id,
    operations: index.operations.length,
    definitions: symbols.size,
    tests,
    distinctObjects: new Set(records.values()).size,
  };
}

export function verify(
  sdkRoot: string,
  program: ts.Program,
  store: GraphStore,
  parent: string,
  id: string
) {
  const previous = store.readRevision(parent).graph;
  const current = store.readRevision(id).graph;
  const affected = impact(previous, current, store.readDefinition);
  const touched = new Set(affected.definitions);
  for (const operation of affected.operations) {
    const target = current.operations[operation];
    if (target) touched.add(target);
  }
  // A test that loses its last resolved call drops out of the graph. Check
  // its original path if the file is still in the compiler program.
  const pending = new Set([...touched].map((key) => key.split('#')[0]));
  const checked: string[] = [];
  const diagnostics = [];
  for (const file of program.getSourceFiles()) {
    const path = relative(sdkRoot, file.fileName).split(sep).join('/');
    if (!pending.delete(path)) continue;
    checked.push(path);
    for (const diagnostic of program.getSemanticDiagnostics(file)) {
      diagnostics.push({
        file: path,
        line:
          file.getLineAndCharacterOfPosition(diagnostic.start ?? 0).line + 1,
        code: diagnostic.code,
        message: ts.flattenDiagnosticMessageText(diagnostic.messageText, ' '),
      });
    }
  }
  for (const key of touched) {
    if (
      Object.hasOwn(current.definitions, key) &&
      pending.has(key.split('#')[0])
    )
      throw new Error(`Missing impacted SDK file ${key}`);
  }
  return { id, parent, affected, checked: checked.sort(), diagnostics };
}
