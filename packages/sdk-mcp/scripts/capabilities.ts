import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import ts from 'typescript6';
import type { Tool } from '../src/tools';
import { hostData } from './host-data';
import { generatedRoute, readRoutes } from './routes';

const hints = [
  'readOnlyHint',
  'destructiveHint',
  'idempotentHint',
  'openWorldHint',
] as const;

function byOperation(tools: Tool[]) {
  const lookup = new Map<string, Tool>();
  for (const tool of tools) {
    for (const name of tool.operations.keys()) {
      if (lookup.has(name)) throw new Error(`Duplicate operation ${name}`);
      lookup.set(name, tool);
    }
  }
  return lookup;
}

type Branch = {
  kind: 'if' | 'ternary' | 'short-circuit';
  arm: 'then' | 'else' | 'right';
  line: number;
};

type RequestEvidence = NonNullable<ReturnType<typeof generatedRoute>> & {
  callLine?: number;
  branches?: Branch[];
};

type Definition = {
  file: string;
  line: number;
  name: string;
  sha256: string;
  source?: string;
  calls: string[];
  requests: RequestEvidence[];
  boundaries: { line: number; expression: string }[];
};

type FunctionNode =
  | ts.MethodDeclaration
  | ts.FunctionDeclaration
  | ts.ArrowFunction
  | ts.FunctionExpression;

// Record direct if, ternary and &&/||/?? conditions only.
// Earlier returns, caller predicates and callback scheduling can still make a call conditional at runtime.
function branchPath(expression: ts.CallExpression, owner: FunctionNode) {
  const branches: Branch[] = [];
  const file = expression.getSourceFile();
  for (
    let child: ts.Node = expression;
    child !== owner && child.parent;
    child = child.parent
  ) {
    const parent = child.parent;
    const line = file.getLineAndCharacterOfPosition(parent.getStart()).line + 1;
    if (ts.isIfStatement(parent) && child !== parent.expression) {
      branches.push({
        kind: 'if',
        arm: child === parent.thenStatement ? 'then' : 'else',
        line,
      });
    } else if (
      ts.isConditionalExpression(parent) &&
      child !== parent.condition
    ) {
      branches.push({
        kind: 'ternary',
        arm: child === parent.whenTrue ? 'then' : 'else',
        line,
      });
    } else if (ts.isBinaryExpression(parent) && child === parent.right) {
      const op = parent.operatorToken.kind;
      if (
        op === ts.SyntaxKind.AmpersandAmpersandToken ||
        op === ts.SyntaxKind.BarBarToken ||
        op === ts.SyntaxKind.QuestionQuestionToken
      )
        branches.push({ kind: 'short-circuit', arm: 'right', line });
    }
  }
  return branches.reverse();
}

/** Traverse only resolved call signatures. A missing edge does not establish purity. */
function definitionsFor(
  checker: ts.TypeChecker,
  sdkRoot: string,
  includeSource: boolean,
  branchEvidence: boolean,
  symbols?: Map<string, ts.Node>
) {
  const nodes = new Map<string, Definition>();

  function visit(node: FunctionNode): string {
    const file = node.getSourceFile();
    const path = relative(sdkRoot, file.fileName).split(sep).join('/');
    const start = node.getStart(file);
    const line = file.getLineAndCharacterOfPosition(start).line + 1;
    const name = node.name?.getText() ?? '<anonymous>';
    const id = `${path}#${start}`;
    if (nodes.has(id)) return id;

    const text = file.text.slice(node.getStart(file, true), node.end);
    const definition: Definition = {
      file: path,
      line,
      name,
      sha256: createHash('sha256').update(text).digest('hex'),
      ...(includeSource ? { source: text } : {}),
      calls: [],
      requests: [],
      boundaries: [],
    };
    // Register before recursion. Multiple entry points and cycles share a node.
    nodes.set(id, definition);
    symbols?.set(id, node);

    function call(expression: ts.CallExpression) {
      const target = checker.getResolvedSignature(expression)?.declaration;
      if (target) {
        const path = relative(sdkRoot, target.getSourceFile().fileName)
          .split(sep)
          .join('/');
        if (
          path.startsWith('src/') &&
          (ts.isMethodDeclaration(target) ||
            ts.isFunctionDeclaration(target) ||
            ts.isArrowFunction(target) ||
            ts.isFunctionExpression(target)) &&
          target.body
        ) {
          const next = visit(target);
          if (!definition.calls.includes(next)) definition.calls.push(next);
          return;
        }
        const service = /^generated\/([^/]+)\/sdk\.gen\.ts$/.exec(path)?.[1];
        if (service && ts.isMethodDeclaration(target)) {
          const request = generatedRoute(service, target);
          if (request) {
            if (branchEvidence) {
              const callLine =
                file.getLineAndCharacterOfPosition(expression.getStart()).line +
                1;
              definition.requests.push({
                ...request,
                callLine,
                branches: branchPath(expression, node),
              });
            } else {
              definition.requests.push(request);
            }
            return;
          }
        }
      }
      const callee = expression.expression;
      definition.boundaries.push({
        line:
          file.getLineAndCharacterOfPosition(expression.getStart()).line + 1,
        expression: ts.isPropertyAccessExpression(callee)
          ? callee.name.text
          : ts.isIdentifier(callee)
            ? callee.text
            : '<expression>',
      });
    }

    function walk(child: ts.Node) {
      if (ts.isCallExpression(child)) call(child);
      ts.forEachChild(child, walk);
    }
    if (node.body) walk(node.body);
    return id;
  }
  return { visit, nodes };
}

function reachable(root: string, nodes: Map<string, Definition>) {
  const keys = new Set<string>();
  const visited = new Set([root]);
  for (const id of visited) {
    const node = nodes.get(id);
    if (!node) throw new Error(`Missing definition ${id}`);
    for (const next of node.calls) visited.add(next);
    for (const request of node.requests) keys.add(request.key);
  }
  return [...keys].sort();
}

export function capabilityIndex(
  sdkRoot: string,
  checker: ts.TypeChecker,
  declarations: Map<string, ts.MethodDeclaration>,
  entityTools: Tool[],
  methodTools: Tool[],
  {
    selected,
    sdkOnly,
    branchEvidence = false,
    symbols,
  }: {
    selected?: string;
    sdkOnly?: boolean;
    branchEvidence?: boolean;
    symbols?: Map<string, ts.Node>;
  } = {}
) {
  const groups = byOperation(entityTools);
  const methods = byOperation(methodTools);
  if (groups.size !== declarations.size || methods.size !== declarations.size)
    throw new Error('Tool groupings and SDK declarations disagree');
  if (selected !== undefined && !declarations.has(selected))
    throw new Error(`Unknown SDK operation ${selected}`);

  const { nodes, visit } = definitionsFor(
    checker,
    sdkRoot,
    selected !== undefined || !!symbols,
    branchEvidence,
    symbols
  );
  const operations = [];
  for (const [name, declaration] of declarations) {
    const group = groups.get(name);
    const method = methods.get(name);
    const operation = method?.operations.get(name);
    if (!group || !method || !operation)
      throw new Error(`Missing tool for ${name}`);
    if (selected !== undefined && selected !== name) continue;
    const definition = visit(declaration);
    operations.push({
      name,
      definition,
      hint: operation.hint,
      group: group.name,
      method: method.name,
      annotations: method.annotations,
      groupDifferences: hints.filter(
        (key) => group.annotations[key] !== method.annotations[key]
      ),
      routeKeys: reachable(definition, nodes),
    });
  }

  const { routes, duplicateOperationIds } = readRoutes(sdkRoot);
  const referenced = new Set(operations.flatMap((entry) => entry.routeKeys));
  const missing = new Set(referenced);
  for (const route of routes) missing.delete(route.key);
  const graph = {
    version: 1,
    operations,
    definitions: Object.fromEntries(nodes),
    missingRoutes: [...missing].sort(),
  };
  if (selected !== undefined)
    return {
      ...graph,
      routes: routes.filter((route) => referenced.has(route.key)),
    };

  // Catalog generation never needs to read the extension SDK or web host.
  if (sdkOnly) return { ...graph, routes, duplicateOperationIds };
  const extension = join(sdkRoot, '../extension-sdk/src');
  const documentedHost = hostData(
    readFileSync(join(extension, 'index.ts'), 'utf8'),
    readFileSync(join(extension, 'generated/manifest.ts'), 'utf8')
  );
  return { ...graph, routes, duplicateOperationIds, documentedHost };
}
