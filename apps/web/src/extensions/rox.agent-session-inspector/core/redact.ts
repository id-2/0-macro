// Strict defense-in-depth redaction for `rox.agent-session-inspector` (Contract v0.1 §19).
// Strips forbidden structural keys (`rawInput`, `rawOutput`, `_meta`, `headers`,
// `authorization`, `env`) at any depth and scrubs secret markers, keys, tokens,
// PEM blocks, JWTs, URL secrets, and high-entropy credentials. Extra user
// patterns are strictly additive and can never weaken built-in redaction.

export const HIDDEN_TOKEN = '[hidden]';

const STRIPPED_KEYS = new Set([
  'rawinput',
  'rawoutput',
  '_meta',
  'headers',
  'authorization',
  'env',
  'environment',
  'cookie',
  'set-cookie',
]);

const BUILTIN_PATTERNS: readonly RegExp[] = [
  /-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z0-9 ]*PRIVATE KEY-----/g,
  /\bBearer\s+[A-Za-z0-9._~+/=-]{8,}\b/gi,
  /\bSECRET-MARKER-[A-Za-z0-9_-]+\b/g,
  /\brox_test_secret_[A-Za-z0-9_-]+\b/g,
  /\bmhns_[A-Za-z0-9_-]{8,}\b/g,
  /\b(?:sk-ant-[A-Za-z0-9_-]{8,}|sk-[A-Za-z0-9_-]{12,}|ghp_[A-Za-z0-9]{12,}|gho_[A-Za-z0-9]{12,}|github_pat_[A-Za-z0-9_]{16,}|xox[bp]-[A-Za-z0-9-]{10,}|(?:AKIA|ASIA)[0-9A-Z]{16})\b/g,
  /\beyJ[A-Za-z0-9_-]{6,}\.[A-Za-z0-9_-]{6,}\.[A-Za-z0-9_-]{6,}\b/g,
  /(https?:\/\/)([^/\s:@]+:[^/\s@]+)@/gi,
  /([?&](?:token|key|api_key|secret|password|sig|code)=)([^&#\s]+)/gi,
  /\b([A-Za-z_][A-Za-z0-9_.-]*(?:TOKEN|SECRET|PASSWORD|PASSWD|API_KEY|APIKEY|AUTH|CREDENTIAL)[A-Za-z0-9_.-]*)\s*([=:])\s*([^\s"',;)}\]]+)/gi,
];

function shannonEntropy(value: string): number {
  const counts = new Map<string, number>();
  for (const ch of value) counts.set(ch, (counts.get(ch) ?? 0) + 1);
  let entropy = 0;
  for (const count of counts.values()) {
    const p = count / value.length;
    entropy -= p * Math.log2(p);
  }
  return entropy;
}

export function parseExtraRedactionPatterns(
  raw: string | readonly string[] | undefined
): RegExp[] {
  if (!raw) return [];
  const items: readonly string[] =
    typeof raw === 'string'
      ? raw
          .split(/[\n,]/)
          .map((s) => s.trim())
          .filter((s) => s.length > 0 && s.length <= 200)
      : raw;
  const compiled: RegExp[] = [];
  for (const pattern of items) {
    try {
      compiled.push(new RegExp(pattern, 'g'));
    } catch {
      // Ignore malformed user pattern; built-in rules remain active.
    }
  }
  return compiled;
}

export function redactString(
  input: string,
  extraPatterns: readonly RegExp[] = [],
  replacement = HIDDEN_TOKEN
): { text: string; count: number } {
  if (!input) return { text: '', count: 0 };
  let out = input;
  let count = 0;

  out = out.replace(BUILTIN_PATTERNS[0]!, () => {
    count += 1;
    return replacement;
  });
  out = out.replace(BUILTIN_PATTERNS[1]!, () => {
    count += 1;
    return `Bearer ${replacement}`;
  });
  for (let i = 2; i <= 6; i++) {
    out = out.replace(BUILTIN_PATTERNS[i]!, () => {
      count += 1;
      return replacement;
    });
  }
  out = out.replace(BUILTIN_PATTERNS[7]!, (_m, scheme: string) => {
    count += 1;
    return `${scheme}${replacement}@`;
  });
  out = out.replace(BUILTIN_PATTERNS[8]!, (_m, prefix: string) => {
    count += 1;
    return `${prefix}${replacement}`;
  });
  out = out.replace(BUILTIN_PATTERNS[9]!, (_m, key: string, sep: string) => {
    count += 1;
    return `${key}${sep}${replacement}`;
  });

  out = out.replace(/\b[A-Za-z0-9+/_-]{32,}\b/g, (match) => {
    if (shannonEntropy(match) > 4.0) {
      count += 1;
      return replacement;
    }
    return match;
  });

  for (const extra of extraPatterns) {
    const flags = extra.flags.includes('g') ? extra.flags : `${extra.flags}g`;
    const re = new RegExp(extra.source, flags);
    out = out.replace(re, () => {
      count += 1;
      return replacement;
    });
  }

  return { text: out, count };
}

/**
 * Recursively strips forbidden structural keys (`rawInput`, `rawOutput`, `_meta`,
 * `headers`, `authorization`, `env`) and redacts all string leaves.
 */
export function sanitizePayload(
  value: unknown,
  extraPatterns: readonly RegExp[] = []
): { value: unknown; redactions: number } {
  if (typeof value === 'string') {
    const r = redactString(value, extraPatterns);
    return { value: r.text, redactions: r.count };
  }
  if (Array.isArray(value)) {
    let total = 0;
    const items = value.map((item) => {
      const cleaned = sanitizePayload(item, extraPatterns);
      total += cleaned.redactions;
      return cleaned.value;
    });
    return { value: items, redactions: total };
  }
  if (typeof value === 'object' && value !== null) {
    let total = 0;
    const out: Record<string, unknown> = {};
    for (const [key, val] of Object.entries(value)) {
      if (STRIPPED_KEYS.has(key.toLowerCase())) {
        total += 1;
        continue;
      }
      const cleaned = sanitizePayload(val, extraPatterns);
      total += cleaned.redactions;
      out[key] = cleaned.value;
    }
    return { value: out, redactions: total };
  }
  return { value, redactions: 0 };
}
