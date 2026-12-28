// Keep the compiler and syntax tree scoped to one file. Between passes retain
// only plain export records and pending import names, never compiler symbols.
import { readFileSync, realpathSync, statSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, relative, resolve } from 'node:path';

const ts = createRequire(
  new URL('../../packages/sdk-mcp/package.json', import.meta.url)
)('typescript6');

const options = {
  module: ts.ModuleKind.ESNext,
  moduleResolution: ts.ModuleResolutionKind.Bundler,
  jsx: ts.JsxEmit.Preserve,
  target: ts.ScriptTarget.Latest,
  types: [],
  noLib: true,
  noResolve: true,
};

function checkerFor(ast) {
  const program = ts.createProgram([ast.fileName], options, {
    getSourceFile: (name) => (name === ast.fileName ? ast : undefined),
    getDefaultLibFileName: () => 'lib.d.ts',
    getCurrentDirectory: () => '/',
    getCanonicalFileName: (name) => name,
    getNewLine: () => '\n',
    useCaseSensitiveFileNames: () => true,
    fileExists: () => false,
    readFile: () => undefined,
  });
  return program.getTypeChecker();
}

// Resolve against tracked source paths only. A tsconfig may describe aliases
// but must not cause reads from node_modules, symlinks or outside the checkout.
function resolver(root, sources, configs) {
  const directories = new Map();
  const host = {
    useCaseSensitiveFileNames: true,
    getCurrentDirectory: () => root,
    readDirectory: () => [],
    fileExists(name) {
      const key = relative(root, name);
      return sources.has(key) || configs.has(key);
    },
    readFile(name) {
      if (!configs.has(relative(root, name))) return;
      if (realpathSync(name) !== name || !statSync(name).isFile())
        throw new Error('unsafe TypeScript config');
      return readFileSync(name, 'utf8');
    },
  };

  function settings(dir) {
    if (directories.has(dir)) return directories.get(dir);
    const path = join(dir, 'tsconfig.json');
    let config = options;
    if (configs.has(relative(root, path))) {
      const json = ts.readConfigFile(path, host.readFile);
      if (json.error) throw new Error('invalid TypeScript config');
      const parsed = ts.parseJsonConfigFileContent(
        json.config,
        host,
        dir,
        {},
        path
      );
      config = { ...options, ...parsed.options };
    } else if (dir !== root) config = settings(dirname(dir));
    directories.set(dir, config);
    return config;
  }

  return (file, specifier) => {
    const path = resolve(root, file);
    const config = settings(dirname(path));
    if (!specifier.startsWith('.') && !config.paths && !config.baseUrl) return;
    const { resolvedModule } = ts.resolveModuleName(
      specifier,
      path,
      config,
      host
    );
    if (!resolvedModule) return;
    const target = relative(root, resolvedModule.resolvedFileName);
    if (!sources.has(target) || target.split('/').includes('node_modules'))
      return;
    if (!/\.[cm]?tsx?$/.test(specifier) && /\.tsx?$/.test(target)) {
      const stem = target.replace(/\.tsx?$/, '');
      if (sources.has(stem + '.ts') && sources.has(stem + '.tsx')) return;
    }
    return target;
  };
}

export function createTypeScriptProject(root, sources, configs = new Set()) {
  const resolveModule = resolver(root, sources, configs);
  const modules = new Map();

  // null means definitely absent. Undefined denotes an unresolved, cyclic or
  // ambiguous path, which must not disappear behind a successful star export.
  function lookup(file, name, seen = new Set()) {
    const data = modules.get(file);
    const label = file + ':' + name;
    if (!data || !name || seen.has(label) || seen.size > 32) return;
    if (data.resolved.has(name)) return data.resolved.get(name);
    seen.add(label);
    let result = null;
    if (data.exports.has(name)) {
      const entry = data.exports.get(name);
      if (typeof entry === 'string') result = entry;
      else if (entry) result = lookup(entry.target, entry.name, seen);
      else result = undefined;
    } else if (name !== 'default') {
      for (const other of data.stars) {
        const match = lookup(other, name, seen);
        if (match === null) continue;
        if (!match || (result && result !== match)) {
          result = undefined;
          break;
        }
        result = match;
      }
    }
    seen.delete(label);
    data.resolved.set(name, result);
    return result;
  }

  return {
    resolveModule,
    modules,
    link(definitions) {
      for (const d of definitions) {
        if (!d.imports) continue;
        for (const { target, name } of d.imports) {
          const symbol = lookup(target, name);
          if (symbol) d.references.push([symbol]);
          else d.unknown.add('import:' + name);
        }
        delete d.imports;
      }
    },
  };
}

// Only descend through literal suites from known imports. Use the case's
// ordinal to keep description text out of metadata. Dynamic generators
// are not enumerated, and test keys can shift when cases are reordered.
function collectTests(ast, runners, declaration, definition, result, nodes) {
  let ordinal = 0;
  function visit(statements) {
    for (const stmt of statements) {
      if (
        !ts.isExpressionStatement(stmt) ||
        !ts.isCallExpression(stmt.expression)
      )
        continue;
      const call = stmt.expression;
      if (!ts.isIdentifier(call.expression)) continue;
      const runner = runners.get(declaration(call.expression));
      if (!runner) continue;
      const [title, body] = call.arguments;
      if (
        !title ||
        !ts.isStringLiteralLike(title) ||
        !body ||
        !(ts.isArrowFunction(body) || ts.isFunctionExpression(body))
      )
        continue;
      if (runner === 'describe') {
        if (ts.isBlock(body.body)) visit(body.body.statements);
        continue;
      }
      if (runner !== 'test' && runner !== 'it') continue;
      ordinal++;
      const d = definition(
        ast.fileName,
        'test',
        String(ordinal),
        stmt.getStart(ast),
        stmt.getEnd()
      );
      d.unsafePatch = true;
      nodes.set(body, d);
      result.push(d);
    }
  }
  visit(ast.statements);
}

export function typescript(file, text, definition, project) {
  const ast = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
  if (ast.parseDiagnostics.length) throw new Error('TypeScript syntax errors');
  const result = [];
  const nodes = new Map();
  const locals = new Map();
  const imports = new Map();
  const runners = new Map();
  const exports = new Map();
  const stars = [];

  function collect(node, kind, name) {
    const d = definition(file, kind, name, node.getStart(ast), node.getEnd());
    result.push(d);
    nodes.set(node, d);
    locals.set(name, file + ':' + name);
  }

  for (const stmt of ast.statements) {
    if (ts.isFunctionDeclaration(stmt) && stmt.name && stmt.body) {
      collect(stmt, 'function', stmt.name.text);
    } else if (ts.isVariableStatement(stmt)) {
      for (const decl of stmt.declarationList.declarations) {
        if (!ts.isIdentifier(decl.name) || !decl.initializer) continue;
        if (
          ts.isArrowFunction(decl.initializer) ||
          ts.isFunctionExpression(decl.initializer)
        )
          collect(decl, 'binding', decl.name.text);
      }
    } else if (ts.isClassDeclaration(stmt) && stmt.name) {
      for (const m of stmt.members) {
        if (ts.isMethodDeclaration(m) && m.body && ts.isIdentifier(m.name))
          collect(m, 'method', stmt.name.text + '.' + m.name.text);
      }
    }
  }
  const isTest = /\.(test|spec)\.[cm]?tsx?$/.test(file);
  if (!project && !isTest) return result;

  function exported(name, entry) {
    exports.set(name, exports.has(name) ? undefined : entry);
  }

  for (const stmt of ast.statements) {
    if (!ts.isImportDeclaration(stmt) || !stmt.importClause) continue;
    const clause = stmt.importClause;
    if (clause.isTypeOnly) continue;
    const target = project?.resolveModule(file, stmt.moduleSpecifier.text);
    if (clause.name) imports.set(clause, { target, name: 'default' });
    const group = clause.namedBindings;
    if (group && ts.isNamedImports(group)) {
      for (const e of group.elements) {
        if (e.isTypeOnly) continue;
        const name = (e.propertyName ?? e.name).text;
        imports.set(e, { target, name });
        if (
          isTest &&
          ['vitest', 'node:test', 'bun:test', '@playwright/test'].includes(
            stmt.moduleSpecifier.text
          )
        )
          runners.set(e, name);
      }
    } else if (group) imports.set(group, { target });
  }
  for (const [decl, entry] of imports) locals.set(decl.name.text, entry);

  for (const stmt of ast.statements) {
    if (ts.isExportDeclaration(stmt) && !stmt.isTypeOnly) {
      const target =
        stmt.moduleSpecifier &&
        project?.resolveModule(file, stmt.moduleSpecifier.text);
      if (!stmt.exportClause) stars.push(target);
      else if (ts.isNamedExports(stmt.exportClause)) {
        for (const e of stmt.exportClause.elements) {
          if (e.isTypeOnly) continue;
          const name = (e.propertyName ?? e.name).text;
          exported(
            e.name.text,
            stmt.moduleSpecifier ? { target, name } : locals.get(name)
          );
        }
      } else exported(stmt.exportClause.name.text, undefined);
    } else if (ts.isExportAssignment(stmt) && !stmt.isExportEquals) {
      exported(
        'default',
        ts.isIdentifier(stmt.expression)
          ? locals.get(stmt.expression.text)
          : undefined
      );
    } else if (
      stmt.modifiers?.some((m) => m.kind === ts.SyntaxKind.ExportKeyword)
    ) {
      if (ts.isVariableStatement(stmt)) {
        for (const decl of stmt.declarationList.declarations) {
          if (ts.isIdentifier(decl.name))
            exported(decl.name.text, locals.get(decl.name.text));
        }
      } else if (ts.isFunctionDeclaration(stmt) && stmt.body && stmt.name) {
        const key = stmt.modifiers.some(
          (m) => m.kind === ts.SyntaxKind.DefaultKeyword
        )
          ? 'default'
          : stmt.name.text;
        exported(key, locals.get(stmt.name.text));
      } else if (
        stmt.name &&
        (ts.isClassDeclaration(stmt) ||
          ts.isEnumDeclaration(stmt) ||
          ts.isModuleDeclaration(stmt))
      ) {
        // An unindexed local export shadows star re-exports with the same name.
        exported(stmt.name.text, undefined);
      }
    }
  }

  if (nodes.size || runners.size) {
    const checker = checkerFor(ast);
    function declaration(name) {
      const symbol = checker.getSymbolAtLocation(name);
      return symbol?.valueDeclaration ?? symbol?.declarations?.[0];
    }

    if (runners.size)
      collectTests(ast, runners, declaration, definition, result, nodes);
    if (!project) return result;
    function reference(d, expr) {
      if (ts.isIdentifier(expr)) {
        const decl = declaration(expr);
        const entry = imports.get(decl);
        if (entry?.name) {
          d.imports ??= [];
          d.imports.push(entry);
        } else if (nodes.has(decl))
          d.references.push([file + ':' + nodes.get(decl).name]);
        else d.unknown.add('unresolved:' + expr.text);
        return;
      }
      if (!ts.isPropertyAccessExpression(expr)) {
        d.unknown.add('dynamic');
        return;
      }
      const receiver = expr.expression;
      const member = expr.name.text;
      if (ts.isIdentifier(receiver)) {
        const decl = declaration(receiver);
        if (decl && ts.isNamespaceImport(decl) && imports.has(decl)) {
          d.imports ??= [];
          d.imports.push({
            target: imports.get(decl).target,
            name: member,
          });
          return;
        }
      }
      if (
        receiver.kind === ts.SyntaxKind.ThisKeyword ||
        ts.isIdentifier(receiver)
      ) {
        const decl = declaration(expr.name);
        if (nodes.has(decl) && ts.isMethodDeclaration(decl)) {
          d.references.push([file + ':' + nodes.get(decl).name]);
          return;
        }
      }
      const part = expr.getText(ast);
      if (/^(sdk|macro)\.(\w+\.)+\w+$/.test(part)) {
        let global = receiver;
        while (ts.isPropertyAccessExpression(global))
          global = global.expression;
        if (ts.isIdentifier(global) && !declaration(global)) {
          d.references.push(['sdk:' + part.slice(part.indexOf('.') + 1)]);
          return;
        }
      }
      d.unknown.add('member:' + member);
    }

    for (const [node, d] of nodes) {
      function visit(n) {
        if (ts.isCallExpression(n) || ts.isNewExpression(n))
          reference(d, n.expression);
        if (ts.isJsxOpeningElement(n) || ts.isJsxSelfClosingElement(n)) {
          if (/^[A-Z]/.test(n.tagName.getText(ast))) reference(d, n.tagName);
        }
        ts.forEachChild(n, visit);
      }
      visit(node);
    }
  }

  project?.modules.set(file, { exports, stars, resolved: new Map() });
  return result;
}
