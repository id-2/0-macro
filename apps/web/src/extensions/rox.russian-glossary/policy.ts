// Protected-fragment and eligibility policy for `rox.russian-glossary` (B17).
// Adapted from g94590/bb-plugin-russian `policy.ts` (MIT, Copyright (c) 2026 Vitalli Fotich).
// Zero network access: only local glossary lookup; logs, form fields, chat messages,
// and code blocks are strictly rejected with `NOT_ELIGIBLE`.

export const POLICY_VERSION = 'rox-russian-glossary-0.1.1';
export const MAX_ENTRY_LENGTH = 2400;

export type SourceKind =
  | 'extension_description'
  | 'command_title'
  | 'tool_hint'
  | 'setting_label'
  | 'log'
  | 'field_value'
  | 'chat_message'
  | 'code_block';

export const ELIGIBLE_SOURCE_KINDS: ReadonlySet<SourceKind> = new Set([
  'extension_description',
  'command_title',
  'tool_hint',
  'setting_label',
]);

export const BASE_NAMES: readonly string[] = [
  'Rox',
  'rox',
  'GitHub',
  'GitLab',
  'Gitea',
  'Linear',
  'Jira',
  'Google',
  'Telegram',
  'Slack',
  'Discord',
  'Notion',
  'PostgreSQL',
  'Postgres',
  'SQLite',
  'Claude',
  'Claude Code',
  'Codex',
  'OpenAI',
  'Anthropic',
  'Gemini',
  'DeepSeek',
  'OpenCode',
  'Cursor',
  'SolidJS',
  'React',
  'TypeScript',
  'JavaScript',
  'Rust',
  'Python',
  'Node.js',
  'Docker',
  'Kubernetes',
  'MCP',
  'ACP',
  'API',
  'CLI',
  'SDK',
  'JSON',
  'HTML',
  'CSS',
  'HTTP',
  'HTTPS',
  'SSH',
  'OAuth',
  'URL',
  'PDF',
  'Markdown',
  'WCAG',
  'OKLCH',
  'AGPL',
  'MIT',
  'macOS',
  'Windows',
  'Linux',
];

export function normalize(text: string): string {
  return text.replace(/\s+/gu, ' ').trim();
}

export function nameSet(extraNames: Iterable<string> = []): Set<string> {
  const result = new Set(BASE_NAMES);
  for (const name of extraNames) {
    const clean = normalize(name);
    if (!clean || clean.length > 200) continue;
    result.add(clean);
    result.add(normalize(clean.replace(/\s*\[[^\]]+\]$/, '')));
  }
  return result;
}

export function parsePreserveSetting(raw: string): string[] {
  return raw
    .split(/\r?\n/)
    .map((line) => normalize(line))
    .filter((line) => line.length > 0 && line.length <= 200);
}

export function isEligibleSourceKind(kind: SourceKind): boolean {
  return ELIGIBLE_SOURCE_KINDS.has(kind);
}

export function isProse(text: string, names: Set<string>): boolean {
  const s = normalize(text);
  if (/[А-Яа-яЁё]/u.test(s)) return false;
  if (
    s.length < 3 ||
    s.length > MAX_ENTRY_LENGTH ||
    !/[A-Za-z]{2}/.test(s) ||
    names.has(s)
  )
    return false;
  if (
    /^(?:https?:\/\/|[~/.]|(?:rox|git|npm|npx|bun|cargo|ssh|scp|curl|node|python3?)\s)/.test(
      s
    )
  )
    return false;
  if (/^[\w@./:+\-]+$/.test(s) || /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(s))
    return false;
  return /[A-Za-z]{2,}[\s,;:!?]/.test(s) || /\s[A-Za-z]{2,}/.test(s);
}

function escapeRegex(s: string): string {
  return s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

export function letterId(index: number): string {
  let result = '';
  let n = index;
  do {
    result = String.fromCharCode(65 + (n % 26)) + result;
    n = Math.floor(n / 26) - 1;
  } while (n >= 0);
  return result;
}

function commandFragments(text: string): string[] {
  const stop =
    'to|and|or|for|with|on|in|from|then|after|before|command|commands|tool|tools|print|prints|finishes|fails|needs|requires|becomes|is|are|was|which|when|while|that|the|a|an';
  const args = String.raw`(?:--?[\w-]+(?:=[^\s,;]+)?|<[^>]+>|"[^"\n]*"|'[^'\n]*'|[~/.@\w:-]+)`;
  const re = new RegExp(
    String.raw`\b(rox|git|npm|npx|bun|pnpm|yarn|cargo|ssh|scp|curl|node|python3?|docker|kubectl)\s+([a-z][\w-]*)(?:[ \t]+(?!(?:${stop})\b)${args}){0,8}`,
    'g'
  );
  const result: string[] = [];
  for (const match of text.matchAll(re)) {
    result.push(match[0]);
  }
  return result;
}

export function protect(
  text: string,
  names: Set<string>
): {
  masked: string;
  fragments: readonly string[];
  restore: (translated: string) => string | null;
} {
  const values: string[] = [];
  const add = (value: string) => {
    const token = `__ROX_KEEP_${letterId(values.length)}__`;
    values.push(value);
    return token;
  };
  const named = [...new Set([...names, ...commandFragments(text)])]
    .filter(Boolean)
    .sort((a, b) => b.length - a.length)
    .map(escapeRegex)
    .join('|');
  const path = String.raw`(?:[~/]|[A-Za-z]:\\)[^\s\x60"'<>;,!?]+`;
  const parts = [
    String.raw`\x60[^\x60]+\x60`,
    String.raw`https?://(?:<[^>]*>|[^\s<>])+`,
    ...(named
      ? [String.raw`(?<![\p{L}\p{N}_])(?:${named})(?![\p{L}\p{N}_])`]
      : []),
    path,
    String.raw`\b[\w.+-]+@[\w.-]+\.[A-Za-z]{2,}\b`,
    String.raw`--[A-Za-z][\w-]*(?:=[^\s,;]+)?`,
    String.raw`\b[\w.-]+\.(?:md|tsx?|jsx?|json|ya?ml|toml|rs|py|sh|csv|txt|html|css|sql)\b`,
    String.raw`\b[A-Z][A-Z0-9]*(?:_[A-Z0-9]+)+\b`,
  ];
  const re = new RegExp(parts.join('|'), 'gu');
  const masked = text.replace(re, add);
  return {
    masked,
    fragments: values,
    restore(translated: string) {
      let result = translated;
      for (let i = 0; i < values.length; i += 1) {
        const token = `__ROX_KEEP_${letterId(i)}__`;
        if (result.split(token).length !== 2) return null;
        result = result.replace(token, () => values[i]!);
      }
      return /__ROX_KEEP_/i.test(result) ? null : result;
    },
  };
}

export function preservesFragments(
  source: string,
  translation: string,
  names: Set<string>
): boolean {
  const required = new Map<string, number>();
  for (const fragment of protect(source, names).fragments) {
    required.set(fragment, (required.get(fragment) ?? 0) + 1);
  }
  for (const [fragment, count] of required) {
    if (translation.split(fragment).length - 1 < count) return false;
  }
  return true;
}
