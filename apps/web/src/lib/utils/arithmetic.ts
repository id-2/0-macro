// Parse once per expression. Only the supplied name resolver can read a field.
// Every operation checks its own result so 1 / (1 / 0) cannot turn into zero.
type Lookup = (name: string) => number | undefined;
type Expression = (field: Lookup) => number | null;

function hasControlChar(value: string): boolean {
  for (let i = 0; i < value.length; i++) {
    if (value.charCodeAt(i) < 0x20) return true;
  }
  return false;
}

export function arithmeticField(name: string): string {
  return /[\\{}]/.test(name) ? `[${JSON.stringify(name)}]` : `{${name}}`;
}

export function compileArithmetic(
  text: string,
  fields = false
): Expression | null {
  if (text.length > 2048) return null;
  let at = 0;
  function peek() {
    while (at < text.length && /\s/.test(text[at])) at++;
    return text[at];
  }
  function readFieldName(token: '{' | '['): string | null {
    let name: string;
    if (token === '[') {
      // Quoted references use a new syntax so persisted {names} retain
      // their literal backslashes. Reinterpreting those would change data.
      const quoted = /^\[\s*("(?:[^"\\]|\\.)*")\s*\]/.exec(text.slice(at));
      if (!quoted || hasControlChar(quoted[1])) return null;
      try {
        name = JSON.parse(quoted[1]);
      } catch {
        return null;
      }
      at += quoted[0].length;
    } else {
      const end = text.indexOf('}', at + 1);
      if (end === -1) return null;
      name = text.slice(at + 1, end);
      if (name.includes('{')) return null;
      at = end + 1;
    }
    name = name.trim();
    return name || null;
  }
  function factor(depth: number): Expression | null {
    if (depth > 64) return null;
    const token = peek();
    if (token === '-' || token === '+') {
      at++;
      const term = factor(depth + 1);
      if (!term || token === '+') return term;
      return (field) => {
        const n = term(field);
        return n === null ? null : -n;
      };
    }
    if (token === '(') {
      at++;
      const inner = sum(depth + 1);
      if (!inner || peek() !== ')') return null;
      at++;
      return inner;
    }
    if (fields && (token === '{' || token === '[')) {
      const name = readFieldName(token);
      if (!name) return null;
      return (field) => {
        const value = field(name);
        return value !== undefined && Number.isFinite(value) ? value : null;
      };
    }
    const literal = /^(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?/i.exec(text.slice(at));
    if (!literal) return null;
    at += literal[0].length;
    const n = Number(literal[0]);
    return Number.isFinite(n) ? () => n : null;
  }

  function combine(
    left: Expression,
    op: string,
    right: Expression
  ): Expression {
    return (field) => {
      const a = left(field);
      const b = right(field);
      if (a === null || b === null) return null;
      let result: number;
      if (op === '+') result = a + b;
      else if (op === '-') result = a - b;
      else if (op === '*') result = a * b;
      else result = a / b;
      return Number.isFinite(result) ? result : null;
    };
  }

  function product(depth: number): Expression | null {
    let value = factor(depth);
    while (value && (peek() === '*' || peek() === '/')) {
      const op = text[at++];
      const right = factor(depth);
      if (!right) return null;
      value = combine(value, op, right);
    }
    return value;
  }

  function sum(depth: number): Expression | null {
    let value = product(depth);
    while (value && (peek() === '+' || peek() === '-')) {
      const op = text[at++];
      const right = product(depth);
      if (!right) return null;
      value = combine(value, op, right);
    }
    return value;
  }
  const result = sum(0);
  peek();
  return at === text.length ? result : null;
}
