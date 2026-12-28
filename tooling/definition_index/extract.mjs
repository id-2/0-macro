// Extract spans and syntax-level references. None of these are effect proofs.
import { createRequire } from 'node:module';
import { posix } from 'node:path';

const ts = createRequire(
  new URL('../../packages/sdk-mcp/package.json', import.meta.url),
)('typescript6');

function definition(file, kind, name, start, end) {
  return {
    file,
    kind,
    name,
    start,
    end,
    key: `${file}#${kind}:${name}`,
    references: [],
    unknown: new Set(),
  };
}

function typescript(file, text) {
  const ast = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
  if (ast.parseDiagnostics.length) throw new Error('TypeScript syntax errors');

  const result = [];
  const imports = new Map();
  for (const stmt of ast.statements) {
    if (!ts.isImportDeclaration(stmt)) continue;
    const clause = stmt.importClause;
    const from = stmt.moduleSpecifier.text;
    if (clause?.name) imports.set(clause.name.text, { from, name: 'default' });
    if (clause?.namedBindings && ts.isNamedImports(clause.namedBindings)) {
      for (const e of clause.namedBindings.elements) {
        imports.set(e.name.text, { from, name: (e.propertyName ?? e.name).text });
      }
    }
  }

  function collect(node, kind, name) {
    const d = definition(file, kind, name, node.getStart(ast), node.getEnd());
    result.push(d);
    function visit(n) {
      if (ts.isCallExpression(n) || ts.isNewExpression(n)) {
        const expr = n.expression;
        const part = expr.getText(ast);
        if (ts.isIdentifier(expr)) add(part);
        else if (/^(sdk|macro)\.(\w+\.)+\w+$/.test(part)) {
          d.references.push([`sdk:${part.slice(part.indexOf('.') + 1)}`]);
        } else if (ts.isPropertyAccessExpression(expr)) {
          d.unknown.add(`member:${expr.name.text}`);
        } else d.unknown.add('dynamic');
      }
      if (ts.isJsxOpeningElement(n) || ts.isJsxSelfClosingElement(n)) {
        const component = n.tagName.getText(ast);
        if (/^[A-Z]/.test(component)) add(component);
      }
      ts.forEachChild(n, visit);
    }
    function add(symbol) {
      const item = imports.get(symbol);
      if (!item) {
        d.references.push([`${file}:${symbol}`]);
        return;
      }
      if (!item.from.startsWith('.')) {
        d.unknown.add(`import:${symbol}`);
        return;
      }
      const base = posix
        .join(posix.dirname(file), item.from)
        .replace(/\.([cm]?[tj]sx?)$/, '');
      const options = ['.ts', '.tsx', '.mts', '.cts', '/index.ts', '/index.tsx'];
      d.references.push(options.map((suffix) => `${base + suffix}:${item.name}`));
    }
    visit(node);
    if (node.modifiers?.some((m) => m.kind === ts.SyntaxKind.DefaultKeyword))
      d.isDefault = true;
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
        ) {
          collect(decl, 'binding', decl.name.text);
        }
      }
    } else if (ts.isClassDeclaration(stmt) && stmt.name) {
      for (const m of stmt.members) {
        if (ts.isMethodDeclaration(m) && m.body && ts.isIdentifier(m.name)) {
          collect(m, 'method', `${stmt.name.text}.${m.name.text}`);
        }
      }
    }
  }
  return result;
}

// The repository also contains raw SQL literals, dollar-quoted bodies, Rust
// lifetimes and nested comments. Do not interpret their contents as code.
function lex(text, sql) {
  const pattern = sql
    ? /\s+|--[^\n]*|\/\*|\$(?:[A-Za-z_]\w*)?\$|'(?:''|[^'])*'|"(?:""|[^"])*"|[A-Za-z_]\w*|./gsy
    : /\s+|\/\/[^\n]*|\/\*|(?:b|c)?r#*"|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])'|[A-Za-z_]\w*|./gsuy;
  const tokens = [];

  for (let m = pattern.exec(text); m; m = pattern.exec(text)) {
    let value = m[0];
    const start = m.index;
    if (value === '"' || (sql && value === "'")) throw new Error('unclosed string');
    if (/^\s|^\/\/|^--/.test(value)) continue;
    if (value === '/*') {
      const comment = /\/\*|\*\//g;
      comment.lastIndex = pattern.lastIndex;
      let depth = 1;
      while (depth) {
        const match = comment.exec(text);
        if (!match) throw new Error('unclosed block comment');
        depth += match[0] === '/*' ? 1 : -1;
      }
      pattern.lastIndex = comment.lastIndex;
      continue;
    }
    let literal;
    if (
      (sql && value.startsWith('$') && value.length > 1) ||
      (!sql && value.endsWith('"') && !value.startsWith('"'))
    ) {
      const endToken = sql ? value : `"${value.slice(value.indexOf('r') + 1, -1)}`;
      const end = text.indexOf(endToken, pattern.lastIndex);
      if (end === -1) throw new Error('unclosed literal');
      if (!sql) literal = text.slice(pattern.lastIndex, end);
      value = '@string';
      pattern.lastIndex = end + endToken.length;
    } else if (value.startsWith('"') || (value.startsWith("'") && value.length > 1)) {
      if (!sql && value.startsWith('"')) literal = value.slice(1, -1);
      if (!(sql && value.startsWith('"'))) value = '@string';
    } else if (sql) value = value.toLowerCase();
    tokens.push({ value, start, end: pattern.lastIndex, literal });
  }
  return tokens;
}

const sqlName = /^(?:[a-z_]\w*|"(?:""|[^"])*")$/;
function relation(tokens, i) {
  if (!sqlName.test(tokens[i]?.value ?? '')) return;
  if (tokens[i + 1]?.value === '.' && sqlName.test(tokens[i + 2]?.value ?? '')) {
    return `${tokens[i].value}.${tokens[i + 2].value}`;
  }
  return tokens[i].value;
}

function relations(d, tokens) {
  for (const [i, t] of tokens.entries()) {
    const indexTable = ['index', 'trigger'].includes(d.kind) && t.value === 'on';
    if (
      !indexTable &&
      !['from', 'join', 'references', 'into', 'update'].includes(t.value)
    )
      continue;
    const name = relation(tokens, i + 1);
    if (name) d.references.push([`relation:${name}`]);
    else d.unknown.add('dynamic relation');
  }
}

function sql(file, text) {
  const tokens = lex(text, true);
  const defs = [];
  let first = 0;
  for (let i = 0; i <= tokens.length; i++) {
    if (i < tokens.length && tokens[i].value !== ';') continue;
    const stmt = tokens.slice(first, i);
    first = i + 1;
    if (stmt[0]?.value !== 'create') continue;
    let j = 1;
    if (stmt[j]?.value === 'or' && stmt[j + 1]?.value === 'replace') j += 2;
    while (
      ['unlogged', 'temporary', 'temp', 'materialized', 'unique'].includes(
        stmt[j]?.value,
      )
    )
      j++;
    const kind = stmt[j++]?.value;
    if (
      !['table', 'view', 'index', 'function', 'procedure', 'type', 'trigger'].includes(
        kind,
      )
    )
      continue;
    if (
      stmt[j]?.value === 'if' &&
      stmt[j + 1]?.value === 'not' &&
      stmt[j + 2]?.value === 'exists'
    )
      j += 3;
    const name = relation(stmt, j);
    if (!name) continue;
    const d = definition(
      file,
      kind,
      name,
      stmt[0].start,
      tokens[i]?.end ?? text.length,
    );
    relations(d, stmt);
    if (['function', 'procedure'].includes(kind)) d.unknown.add('SQL body');
    defs.push(d);
  }
  return defs;
}

function rustStart(tokens, i) {
  if (tokens[i - 1]?.value === '@string' && tokens[i - 2]?.value === 'extern') i--;
  while (['extern', 'async', 'const', 'unsafe'].includes(tokens[i - 1]?.value)) i--;
  if (tokens[i - 1]?.value === ')') {
    let j = i - 2;
    while (j >= 0 && /^[\w:]+$/.test(tokens[j].value)) j--;
    if (tokens[j]?.value === '(' && tokens[j - 1]?.value === 'pub') i = j;
  }
  if (tokens[i - 1]?.value === 'pub') i--;
  return tokens[i].start;
}

function rust(file, text) {
  const tokens = lex(text, false);
  const defs = [];
  const scopes = [];
  let first = 0;
  for (const [i, t] of tokens.entries()) {
    if (t.value === ';') first = i + 1;
    if (t.value === '{') {
      const header = tokens.slice(first, i).map((tok) => tok.value);
      const index = header.findIndex((s) => ['impl', 'trait', 'mod'].includes(s));
      scopes.push(index === -1 ? '' : header.slice(index).join(' '));
      first = i + 1;
    }
    if (t.value === '}') {
      scopes.pop();
      first = i + 1;
    }
    if (t.value !== 'fn' || !/^[A-Za-z_]\w*$/.test(tokens[i + 1]?.value ?? ''))
      continue;
    let j = i + 2;
    while (j < tokens.length && !['{', ';'].includes(tokens[j].value)) j++;
    if (tokens[j]?.value !== '{') continue;
    const name = [...scopes.filter(Boolean), tokens[i + 1].value].join('::');
    const d = definition(file, 'fn', name, rustStart(tokens, i), 0);
    let depth = 1;
    for (j++; j < tokens.length; j++) {
      const token = tokens[j];
      if (token.value === '{') depth++;
      if (token.value === '}') depth--;
      if (!depth) break;
      if (
        token.literal &&
        /\b(select|delete|update|insert|from)\b/i.test(token.literal)
      ) {
        relations(d, lex(token.literal, true));
      }
      if (!/^[A-Za-z_]\w*$/.test(token.value)) continue;
      if (tokens[j + 1]?.value === '!') d.unknown.add(`macro:${token.value}`);
      if (tokens[j + 1]?.value !== '(') continue;
      if (['.', ':'].includes(tokens[j - 1].value))
        d.unknown.add(`member:${token.value}`);
      else d.references.push([`${file}:${token.value}`]);
    }
    if (depth) throw new Error('unclosed function');
    d.end = tokens[j].end;
    defs.push(d);
  }
  return defs;
}

export function extract(file, text) {
  if (file.endsWith('.sql')) return sql(file, text);
  if (file.endsWith('.rs')) return rust(file, text);
  return typescript(file, text);
}
