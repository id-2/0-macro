// Client-side model for `rox.agent.action-review`.

import type { Host } from '@rox-one/extension-sdk';

export type RiskLevelView = 'low' | 'medium' | 'high';
export type VerdictView = 'run' | 'prompt' | 'refuse';
export type AdvisorRuleAction = 'warn' | 'hold';

export interface ReviewRecordView {
  readonly callId: string;
  readonly sessionId: string;
  readonly toolName: string;
  readonly modelDecision: 'allow' | 'deny' | null;
  readonly risk: RiskLevelView | null;
  readonly reason: string | null;
  readonly hostVerdict: VerdictView;
  readonly effectiveVerdict: VerdictView;
}

export interface ReviewStatusResult {
  readonly sessionId: string;
  readonly reviews: readonly ReviewRecordView[];
}

export interface AdvisorRule {
  readonly id: string;
  readonly toolPattern: string;
  readonly riskLevel: RiskLevelView;
  /** Monotonic narrowing only: no rule may allow or weaken host policy. */
  readonly action: AdvisorRuleAction;
  readonly enabled: boolean;
  readonly reason: string;
}

export interface ParsedSummaryDiff {
  readonly path: string;
  readonly kind: 'modified' | 'added' | 'deleted';
  readonly additions: number;
  readonly deletions: number;
  readonly patch: string;
}

export const ADVISOR_RULES_STORAGE_KEY = 'advisor/rules';
export const MAX_ADVISOR_TIMEOUT_MS = 500;
const MAX_PATTERN_LENGTH = 128;

function hasControlChars(text: string): boolean {
  for (let i = 0; i < text.length; i++) {
    const code = text.charCodeAt(i);
    if (code < 32 || code === 127) return true;
  }
  return false;
}

export function isValidAdvisorRule(rule: AdvisorRule): boolean {
  const pattern = rule.toolPattern.trim();
  if (
    pattern.length === 0 ||
    pattern.length > MAX_PATTERN_LENGTH ||
    hasControlChars(pattern)
  ) {
    return false;
  }
  if (
    rule.riskLevel !== 'low' &&
    rule.riskLevel !== 'medium' &&
    rule.riskLevel !== 'high'
  ) {
    return false;
  }
  if (rule.action !== 'warn' && rule.action !== 'hold') {
    return false;
  }
  if (rule.action === 'hold' && rule.reason.trim().length === 0) {
    return false;
  }
  return true;
}

export function matchesToolPattern(pattern: string, toolName: string): boolean {
  const p = pattern.trim().toLowerCase();
  const t = toolName.trim().toLowerCase();
  if (!p || !t) return false;
  if (p === '*') return true;
  const escaped = p.replace(/[.+?^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '.*');
  return new RegExp(`^${escaped}$`).test(t);
}

export function evaluateAdvisorRules(
  rules: readonly AdvisorRule[],
  toolName: string
): AdvisorRule[] {
  return rules.filter(
    (rule) => rule.enabled && matchesToolPattern(rule.toolPattern, toolName)
  );
}

export function parseSummaryDiff(
  summary: string,
  toolName?: string
): ParsedSummaryDiff | null {
  const trimmed = summary.trim();
  if (!trimmed) return null;
  const lines = trimmed.split(/\r?\n/);
  const hasDiffHeader =
    lines.some((line) => line.startsWith('@@ ')) ||
    (lines.some((line) => line.startsWith('--- ')) &&
      lines.some((line) => line.startsWith('+++ ')));
  if (!hasDiffHeader) return null;

  let path = toolName ? `tool/${toolName}` : 'call-summary';
  for (const line of lines) {
    if (line.startsWith('+++ ')) {
      const candidate = line.slice(4).trim().replace(/^b\//, '');
      if (candidate && candidate !== '/dev/null') {
        path = candidate;
        break;
      }
    }
  }
  let additions = 0;
  let deletions = 0;
  for (const line of lines) {
    if (line.startsWith('+') && !line.startsWith('+++')) additions += 1;
    if (line.startsWith('-') && !line.startsWith('---')) deletions += 1;
  }
  const hasHeader = lines.some((line) => line.startsWith('--- '));
  const patch = hasHeader
    ? trimmed
    : `--- a/${path}\n+++ b/${path}\n${trimmed}`;
  return {
    path,
    kind: deletions === 0 && additions > 0 ? 'added' : 'modified',
    additions,
    deletions,
    patch,
  };
}

export async function loadReviews(
  host: Host,
  sessionId: string
): Promise<ReviewRecordView[]> {
  await host.data.sessions.get(sessionId);
  const idx = await host.storage.get<string[]>(`session/${sessionId}/reviews`);
  if (!idx || !Array.isArray(idx.value)) return [];
  const items: ReviewRecordView[] = [];
  for (const callId of idx.value) {
    const rec = await host.storage.get<ReviewRecordView>(
      `review/${sessionId}/${callId}`
    );
    if (rec?.value) items.push(rec.value);
  }
  return items;
}

export async function loadReviewForRequest(
  host: Host,
  sessionId: string,
  requestId: string
): Promise<ReviewRecordView | null> {
  await host.data.sessions.get(sessionId);
  const rec = await host.storage.get<ReviewRecordView>(
    `review/${sessionId}/${requestId}`
  );
  return rec?.value ?? null;
}

export async function loadAdvisorRules(host: Host): Promise<AdvisorRule[]> {
  const stored = await host.storage.get<AdvisorRule[]>(
    ADVISOR_RULES_STORAGE_KEY
  );
  if (!stored || !Array.isArray(stored.value)) return [];
  return stored.value.filter(
    (entry): entry is AdvisorRule =>
      entry !== null &&
      typeof entry === 'object' &&
      typeof entry.id === 'string' &&
      typeof entry.toolPattern === 'string' &&
      typeof entry.reason === 'string' &&
      typeof entry.enabled === 'boolean' &&
      isValidAdvisorRule(entry)
  );
}

export async function saveAdvisorRules(
  host: Host,
  rules: readonly AdvisorRule[]
): Promise<void> {
  const sanitized: AdvisorRule[] = [];
  for (const rule of rules) {
    if (!isValidAdvisorRule(rule)) {
      throw new Error('invalid_advisor_rule');
    }
    sanitized.push({
      id: rule.id,
      toolPattern: rule.toolPattern.trim(),
      riskLevel: rule.riskLevel,
      action: rule.action,
      enabled: rule.enabled,
      reason: rule.reason.trim(),
    });
  }
  await host.storage.set(ADVISOR_RULES_STORAGE_KEY, sanitized);
}
