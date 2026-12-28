// Extract spans and syntax-level references. None of these are effect proofs.
import { typescript } from './typescript.mjs';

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
    if (value === '"' || (sql && value === "'"))
      throw new Error('unclosed string');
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
      const endToken = sql
        ? value
        : `"${value.slice(value.indexOf('r') + 1, -1)}`;
      const end = text.indexOf(endToken, pattern.lastIndex);
      if (end === -1) throw new Error('unclosed literal');
      literal = text.slice(pattern.lastIndex, end);
      value = '@string';
      pattern.lastIndex = end + endToken.length;
    } else if (
      value.startsWith('"') ||
      (value.startsWith("'") && value.length > 1)
    ) {
      if (!sql && value.startsWith('"'))
        literal = value.slice(1, -1).replaceAll('\\"', '"');
      if (!(sql && value.startsWith('"'))) value = '@string';
    } else if (sql) value = value.toLowerCase();
    tokens.push({ value, start, end: pattern.lastIndex, literal });
  }
  return tokens;
}

const sqlName = /^(?:[a-z_]\w*|"(?:""|[^"])*")$/;

function identifier(token) {
  const name = token?.value;
  if (!name || !sqlName.test(name)) return;
  // PostgreSQL folds unquoted identifiers to lower case. Preserve the
  // distinction between e.g. "Notes" and notes.
  return /^"[a-z_]\w*"$/.test(name) ? name.slice(1, -1) : name;
}

function relation(tokens, i) {
  const name = identifier(tokens[i]);
  if (!name) return;
  if (tokens[i + 1]?.value !== '.') return name;
  const table = identifier(tokens[i + 2]);
  if (table && tokens[i + 3]?.value !== '.') return `${name}.${table}`;
}

function relations(d, tokens) {
  const locals = new Set();
  for (const [i, t] of tokens.entries()) {
    // A CTE in the same statement can shadow a physical relation. Do not
    // connect an unqualified reference to a table in that case.
    if (
      t.value === 'as' &&
      ['(', 'materialized', 'not'].includes(tokens[i + 1]?.value)
    )
      locals.add(identifier(tokens[i - 1]));
  }
  for (const [i, t] of tokens.entries()) {
    const indexTable =
      ['index', 'trigger'].includes(d.kind) && t.value === 'on';
    if (
      !indexTable &&
      !['from', 'join', 'references', 'into', 'update'].includes(t.value)
    )
      continue;
    if (
      t.value === 'update' &&
      ['do', 'for', 'on'].includes(tokens[i - 1]?.value)
    )
      continue;
    const j = tokens[i + 1]?.value === 'only' ? i + 2 : i + 1;
    const name = relation(tokens, j);
    if (!name) d.unknown.add('dynamic relation');
    else if (locals.has(name)) d.unknown.add(`local relation:${name}`);
    else if (['from', 'join'].includes(t.value) && tokens[j + 1]?.value === '(')
      d.unknown.add(`set function:${name}`);
    else d.references.push([`relation:${name}`]);
  }
}

function sql(file, text, offset = 0, conditional = false) {
  const tokens = lex(text, true);
  const defs = [];
  let first = 0;
  for (let i = 0; i <= tokens.length; i++) {
    if (i < tokens.length && tokens[i].value !== ';') continue;
    const stmt = tokens.slice(first, i);
    first = i + 1;
    if (!stmt.length) continue;
    // The baseline wraps DDL in DO $$ BEGIN IF ... THEN CREATE ...; END $$.
    // Only descend into a top-level DO block, never an EXECUTE string.
    if (!conditional && stmt[0].value === 'do' && stmt[1]?.literal) {
      const inner = stmt[1];
      const start = inner.start + text.slice(inner.start + 1).indexOf('$') + 2;
      defs.push(...sql(file, inner.literal, start, true));
      continue;
    }
    if (conditional) {
      const create = stmt.findIndex((t) => t.value === 'create');
      if (create < 0) continue;
      stmt.splice(0, create);
    }
    const start = offset + stmt[0].start;
    const end = offset + (tokens[i]?.end ?? text.length);
    if (stmt[0].value !== 'create') {
      // SQLx query_file! consumes a single statement relative to the crate.
      if (
        stmt.length === tokens.length - Number(tokens.at(-1).value === ';') &&
        ['select', 'with', 'insert', 'update', 'delete'].includes(
          stmt[0].value
        ) &&
        !file.split('/').includes('migrations')
      ) {
        const query = definition(file, 'query', 'statement', start, end);
        query.symbols = [`sql-file:${file}`];
        relations(query, stmt);
        defs.push(query);
      }
      continue;
    }
    let j = 1;
    if (stmt[j]?.value === 'or' && stmt[j + 1]?.value === 'replace') j += 2;
    while (
      ['unlogged', 'temporary', 'temp', 'materialized', 'unique'].includes(
        stmt[j]?.value
      )
    )
      j++;
    const kind = stmt[j++]?.value;
    if (
      ![
        'table',
        'view',
        'index',
        'function',
        'procedure',
        'type',
        'trigger',
      ].includes(kind)
    )
      continue;
    if (kind === 'index' && stmt[j]?.value === 'concurrently') j++;
    if (
      stmt[j]?.value === 'if' &&
      stmt[j + 1]?.value === 'not' &&
      stmt[j + 2]?.value === 'exists'
    )
      j += 3;
    const name = relation(stmt, j);
    if (!name) continue;
    const d = definition(file, kind, name, start, end);
    if (['table', 'view'].includes(kind) && !name.includes('.'))
      d.symbols = [`relation:public.${name}`];
    relations(d, stmt);
    if (conditional) d.unknown.add('conditional DDL');
    if (['function', 'procedure'].includes(kind)) d.unknown.add('SQL body');
    defs.push(d);
  }
  return defs;
}

function rustStart(tokens, i) {
  if (tokens[i - 1]?.value === '@string' && tokens[i - 2]?.value === 'extern')
    i--;
  while (['extern', 'async', 'const', 'unsafe'].includes(tokens[i - 1]?.value))
    i--;
  if (tokens[i - 1]?.value === ')') {
    let j = i - 2;
    while (j >= 0 && /^[\w:]+$/.test(tokens[j].value)) j--;
    if (tokens[j]?.value === '(' && tokens[j - 1]?.value === 'pub') i = j;
  }
  if (tokens[i - 1]?.value === 'pub') i--;
  return tokens[i].start;
}

// Limit paths to conventional modules in the same crate. Keep alternate
// roots and conditional imports ambiguous rather than picking a winner.
function rustModule(file) {
  const parts = file.slice(0, -3).split('/');
  const src = parts.lastIndexOf('src');
  if (src < 0 || parts[src + 1] === 'bin') return;
  const path = parts.slice(src + 1);
  if (
    path.at(-1) === 'mod' ||
    (path.length === 1 && ['main', 'lib'].includes(path[0]))
  )
    path.pop();
  return { root: parts.slice(0, src).join('/'), path };
}

function rustSymbol(module, path) {
  return `rust:${module.root}/src::${path.join('::')}`;
}

// Flatten top-level use trees, including aliases in grouped imports.
function rustImports(tokens) {
  const imports = new Map();
  let depth = 0;
  for (let i = 0; i < tokens.length; i++) {
    const token = tokens[i].value;
    if (token === '{') depth++;
    if (token === '}') depth--;
    if (depth || token !== 'use') continue;
    const stack = [];
    let path = [];
    let alias;
    while (++i < tokens.length) {
      const part = tokens[i].value;
      if (part === '{') stack.push(path.slice());
      else if (part === 'as') alias = tokens[++i]?.value;
      else if ([',', '}', ';'].includes(part)) {
        if (path.length > (stack.at(-1)?.length ?? 0)) {
          if (path.at(-1) === 'self') path.pop();
          const label = alias || path.at(-1);
          if (label && label !== '*')
            imports.set(label, imports.has(label) ? null : path);
        }
        if (part === ';') break;
        if (part === '}') stack.pop();
        path = stack.at(-1)?.slice() ?? [];
        alias = undefined;
      } else if (part !== ':') path.push(part);
    }
  }
  return imports;
}

const rustIdentifier = /^[A-Za-z_]\w*$/;
function rustCall(d, tokens, i, context) {
  const { module, owner, imports, scope } = context;
  const label = tokens[i].value;
  const member = tokens[i - 1]?.value === '.';
  if (member && tokens[i - 2]?.value !== 'self') {
    d.unknown.add(`member:${label}`);
    return;
  }
  const path = [label];
  while (
    tokens[i - 1]?.value === ':' &&
    tokens[i - 2]?.value === ':' &&
    rustIdentifier.test(tokens[i - 3]?.value ?? '')
  ) {
    path.unshift(tokens[i - 3].value);
    i -= 3;
  }
  if (member || path[0] === 'Self') {
    if (!owner || path.length > 2) d.unknown.add(`member:${label}`);
    else d.references.push([`${d.file}:${scope}::${label}`]);
    return;
  }

  const alias = imports.get(path[0]);
  if (alias === null) {
    d.unknown.add(`ambiguous import:${path[0]}`);
    return;
  }
  if (alias) path.splice(0, 1, ...alias);
  if (path.length === 1 && !alias && !context.inline) {
    d.references.push([`${d.file}:${label}`]);
    return;
  }
  if (!module || (alias && !['crate', 'self', 'super'].includes(path[0]))) {
    d.unknown.add(`path:${path.join('::')}`);
    return;
  }

  const base = module.path.slice();
  if (path[0] === 'crate') {
    base.length = 0;
    path.shift();
  } else if (path[0] === 'self') path.shift();
  while (path[0] === 'super') {
    if (!base.length) {
      d.unknown.add(`path:${path.join('::')}`);
      return;
    }
    base.pop();
    path.shift();
  }
  d.references.push([rustSymbol(module, [...base, ...path])]);
}

function rustSql(d, literal) {
  if (!/\b(select|delete|update|insert|from|join|references)\b/i.test(literal))
    return;
  try {
    relations(d, lex(literal, true));
  } catch {
    // Formatted fragments and prose can contain unmatched SQL quotes.
    // Mark this boundary without dropping the enclosing Rust file.
    d.unknown.add('unparsed SQL literal');
  }
}

function queryFile(d, tokens, i, module) {
  for (let j = i + 3; j < i + 32 && tokens[j]; j++) {
    if ([';', ')'].includes(tokens[j].value)) break;
    const path = tokens[j].literal;
    if (path === undefined) continue;
    if (
      module &&
      /^(?:\.\/)?[\w./-]+\.sql$/.test(path) &&
      !path.startsWith('/') &&
      !path.split('/').includes('..')
    ) {
      const prefix = module.root ? `${module.root}/` : '';
      d.references.push([`sql-file:${prefix}${path.replace(/^\.\//, '')}`]);
      return;
    }
    break;
  }
  d.unknown.add('dynamic query file');
}

function rust(file, text) {
  const tokens = lex(text, false);
  const defs = [];
  const scopes = [];
  const module = rustModule(file);
  const imports = rustImports(tokens);
  let first = 0;
  for (const [i, t] of tokens.entries()) {
    if (t.value === ';') first = i + 1;
    if (t.value === '{') {
      const header = tokens.slice(first, i).map((tok) => tok.value);
      const index = header.findIndex((s) =>
        ['impl', 'trait', 'mod', 'fn'].includes(s)
      );
      scopes.push(
        index === -1 || header[index] === 'fn'
          ? ''
          : header.slice(index).join(' ')
      );
      first = i + 1;
    }
    if (t.value === '}') {
      scopes.pop();
      first = i + 1;
    }
    if (t.value !== 'fn' || !rustIdentifier.test(tokens[i + 1]?.value ?? ''))
      continue;
    let j = i + 2;
    let parens = 0;
    for (; j < tokens.length; j++) {
      const symbol = tokens[j].value;
      if (['(', '['].includes(symbol)) parens++;
      if ([')', ']'].includes(symbol)) parens--;
      if (!parens && ['{', ';'].includes(symbol)) break;
    }
    if (tokens[j]?.value !== '{') continue;
    const label = tokens[i + 1].value;
    const name = [...scopes.filter(Boolean), label].join('::');
    const d = definition(file, 'fn', name, rustStart(tokens, i), 0);
    const inline = scopes
      .filter((s) => /^mod \w+$/.test(s))
      .map((s) => s.slice(4));
    const owner = scopes.find((s) => /^(impl|trait) /.test(s));
    const location = module && {
      root: module.root,
      path: [...module.path, ...inline],
    };
    const context = {
      module: location,
      owner,
      scope: scopes.join('::'),
      imports: inline.length ? new Map() : imports,
      inline: inline.length > 0,
    };
    // A leading const argument in a generic return type can resemble a
    // function body. Never offer to patch a potentially truncated span.
    if (['<', ',', '='].includes(tokens[j - 1]?.value)) d.unsafePatch = true;
    // Local and macro-generated declarations have no reliable module path.
    if (scopes.length !== inline.length + Number(!!owner)) {
      d.unsafePatch = true;
      d.unknown.add('nested Rust declaration');
    } else if (location && (!owner || /^impl \w+$/.test(owner))) {
      const path = location.path.slice();
      if (owner) path.push(owner.slice(5));
      d.symbols = [rustSymbol(location, [...path, label])];
    }

    let depth = 1;
    for (j++; j < tokens.length; j++) {
      const token = tokens[j];
      if (token.value === '{') depth++;
      if (token.value === '}') depth--;
      if (!depth) break;
      if (token.literal) rustSql(d, token.literal);
      if (!rustIdentifier.test(token.value)) continue;
      if (tokens[j + 1]?.value === '!') {
        if (/^query_file(?:_as|_scalar)?$/.test(token.value))
          queryFile(d, tokens, j, module);
        else d.unknown.add(`macro:${token.value}`);
      }
      if (tokens[j + 1]?.value === '(') rustCall(d, tokens, j, context);
    }
    if (depth) throw new Error('unclosed function');
    d.end = tokens[j].end;
    defs.push(d);
  }
  return defs;
}

export function extract(file, text, project) {
  if (file.endsWith('.sql')) return sql(file, text);
  if (file.endsWith('.rs')) return rust(file, text);
  return typescript(file, text, definition, project);
}
