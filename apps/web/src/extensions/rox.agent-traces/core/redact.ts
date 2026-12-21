// Defense-in-depth secret redaction for `rox.agent-traces` (Contract v0.1 §19).
// Replaces keys, tokens, passwords, PEM blocks, JWTs, URL secrets, test secret
// markers, and high-entropy credentials with `[redacted]`. Extra user patterns
// are strictly additive and can never disable built-in rules.

export const REDACTED = '[redacted]';

const BUILTIN_PATTERNS: readonly RegExp[] = [
  // PEM private key blocks
  /-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z0-9 ]*PRIVATE KEY-----/g,
  // Bearer authorization tokens
  /\bBearer\s+[A-Za-z0-9._~+/=-]{8,}\b/gi,
  // Rox tokens & known test secret fixtures
  /\bmhns_[A-Za-z0-9_-]{8,}\b/g,
  /\brox_test_secret_[A-Za-z0-9_-]+\b/g,
  /\bSECRET-MARKER-[A-Za-z0-9_-]+\b/g,
  // Provider API keys (OpenAI, Anthropic, GitHub, Slack, AWS)
  /\b(?:sk-ant-[A-Za-z0-9_-]{8,}|sk-[A-Za-z0-9_-]{12,}|ghp_[A-Za-z0-9]{12,}|gho_[A-Za-z0-9]{12,}|github_pat_[A-Za-z0-9_]{16,}|xox[bp]-[A-Za-z0-9-]{10,}|(?:AKIA|ASIA)[0-9A-Z]{16})\b/g,
  // JWT tokens (3 base64url segments starting with eyJ)
  /\beyJ[A-Za-z0-9_-]{6,}\.[A-Za-z0-9_-]{6,}\.[A-Za-z0-9_-]{6,}\b/g,
  // URL userinfo secrets (https://user:pass@host)
  /(https?:\/\/)([^/\s:@]+:[^/\s@]+)@/gi,
  // URL query secrets (?token=..., &api_key=..., etc.)
  /([?&](?:token|key|api_key|secret|password|sig|code)=)([^&#\s]+)/gi,
  // Key=value assignments in shell commands, headers, or tool output
  /\b([A-Za-z_][A-Za-z0-9_.-]*(?:TOKEN|SECRET|PASSWORD|PASSWD|API_KEY|APIKEY|AUTH|CREDENTIAL)[A-Za-z0-9_.-]*)\s*([=:])\s*([^\s"',;)}\]]+)/gi,
];

function shannonEntropy(value: string): number {
  const counts = new Map<string, number>();
  for (const ch of value) {
    counts.set(ch, (counts.get(ch) ?? 0) + 1);
  }
  let entropy = 0;
  for (const count of counts.values()) {
    const p = count / value.length;
    entropy -= p * Math.log2(p);
  }
  return entropy;
}

function scrubHighEntropyRuns(input: string): string {
  return input.replace(/\b[A-Za-z0-9+/_-]{32,}\b/g, (match) => {
    // Preserve pure hex UUIDs or lowercase identifiers with low entropy.
    if (shannonEntropy(match) > 4.0) return REDACTED;
    return match;
  });
}

export function parseExtraPatterns(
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
      // Invalid user regex is ignored rather than disabling built-in redaction.
    }
  }
  return compiled;
}

export function scrubText(
  input: string,
  extraPatterns: readonly RegExp[] = []
): { text: string; redactions: number } {
  if (!input) return { text: '', redactions: 0 };
  let out = input;
  let redactions = 0;

  // Apply URL userinfo, URL query, and KEY=VAL patterns preserving keys/prefixes.
  out = out.replace(BUILTIN_PATTERNS[0]!, () => {
    redactions += 1;
    return REDACTED;
  });
  out = out.replace(BUILTIN_PATTERNS[1]!, () => {
    redactions += 1;
    return `Bearer ${REDACTED}`;
  });
  for (let i = 2; i <= 6; i++) {
    out = out.replace(BUILTIN_PATTERNS[i]!, () => {
      redactions += 1;
      return REDACTED;
    });
  }
  out = out.replace(BUILTIN_PATTERNS[7]!, (_m, scheme: string) => {
    redactions += 1;
    return `${scheme}${REDACTED}@`;
  });
  out = out.replace(BUILTIN_PATTERNS[8]!, (_m, prefix: string) => {
    redactions += 1;
    return `${prefix}${REDACTED}`;
  });
  out = out.replace(BUILTIN_PATTERNS[9]!, (_m, key: string, sep: string) => {
    redactions += 1;
    return `${key}${sep}${REDACTED}`;
  });

  const beforeEntropy = out;
  out = scrubHighEntropyRuns(out);
  if (out !== beforeEntropy) redactions += 1;

  for (const extra of extraPatterns) {
    const flags = extra.flags.includes('g') ? extra.flags : `${extra.flags}g`;
    const re = new RegExp(extra.source, flags);
    out = out.replace(re, () => {
      redactions += 1;
      return REDACTED;
    });
  }

  return { text: out, redactions };
}
