export interface SubstitutionResult {
  readonly rendered: string;
  readonly variables: readonly string[];
  readonly unresolved: readonly string[];
}

const PLACEHOLDER_PATTERN = /\{\{\s*([a-zA-Z_][a-zA-Z0-9_-]{0,40})\s*\}\}/g;

export function extractVariables(body: string): string[] {
  const seen = new Set<string>();
  const result: string[] = [];
  for (const match of body.matchAll(PLACEHOLDER_PATTERN)) {
    const name = match[1];
    if (name && !seen.has(name)) {
      seen.add(name);
      result.push(name);
    }
  }
  return result;
}

export function substituteVariables(
  body: string,
  values: Readonly<Record<string, string>>
): SubstitutionResult {
  const variables = extractVariables(body);
  const unresolvedSet = new Set<string>();
  const rendered = body.replace(PLACEHOLDER_PATTERN, (full, rawName) => {
    const name = String(rawName);
    const replacement = values[name];
    if (typeof replacement === 'string' && replacement.trim().length > 0) {
      return replacement;
    }
    unresolvedSet.add(name);
    return full;
  });
  return {
    rendered,
    variables,
    unresolved: variables.filter((name) => unresolvedSet.has(name)),
  };
}
