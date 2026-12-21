/**
 * Shadow policy measurement: how often a shadow `deny` or `confirm` falls on
 * a tool call that would otherwise succeed, from the Worker's exported
 * `mcp_chatgpt.tool_call` spans in Datadog.
 *
 *   bun run shadow-report <dev|prod> [--since <ISO>] [--until <ISO>]
 *
 * Needs DD_API_KEY and DD_APP_KEY in the environment; DD_SITE defaults to
 * us5.datadoghq.com. EFFECT_POLICY_PROFILES, the value enforce will use,
 * names the profile revision the window must have measured; only its digest
 * is printed. Prints JSON with counts and operation names only (spans carry
 * no identifiers or arguments) and exits 0 only when the enforce gate is met.
 */
import { setTimeout as sleep } from 'node:timers/promises';
import { unstable_readConfig as readConfig } from 'wrangler';
import type { ErrorCode } from '@rox-one/sdk-mcp';
import { PROFILES, profilesRevision } from '../src/config';

/** A Worker environment may switch to `enforce` only past these bounds. */
export const GATE = { maxFalseBlockRate: 0.01, minCalls: 500, minDays: 7 };

const DAY_MS = 86_400_000;
/** Default lookback: wide enough to hold 7 days between first and last call. */
const LOOKBACK_DAYS = 14;
const PAGE_LIMIT = 1000;
const REQUEST_TIMEOUT_MS = 60_000;
const RATE_LIMIT_RETRIES = 5;
const DECISIONS = ['allow', 'confirm', 'deny'] as const;
type Decision = (typeof DECISIONS)[number];
/** Every `mcp.outcome` the Worker writes; any other value is malformed. */
const OUTCOMES: ReadonlySet<string> = new Set([
  'ok',
  'error',
  'confirmation_required',
  ...([
    'invalid',
    'not_found',
    'forbidden',
    'conflict',
    'rate_limited',
    'internal',
  ] satisfies ErrorCode[]),
]);

export type ShadowCall = {
  /** Epoch milliseconds. */
  start: number;
  /** The SDK operation, or the tool name for tools without one. */
  operation: string;
  decision: Decision;
  /** `mcp.outcome`; `unknown` when the span has none. */
  outcome: string;
  /** `mcp.policy.profiles`: the profile revision that decided, or `none`. */
  profiles: string;
};

/** Span search query for one deployment environment's shadow decisions. */
export function shadowQuery(environment: string) {
  return `service:mcp-chatgpt-worker env:${environment} resource_name:mcp_chatgpt.tool_call @mcp.policy.mode:shadow`;
}

function dig(value: unknown, path: string): unknown {
  for (const key of path.split('.')) {
    if (typeof value !== 'object' || value === null) return undefined;
    value = (value as Record<string, unknown>)[key];
  }
  return value;
}

/** A span event's attributes as a shadow call, or undefined if it is none. */
export function shadowCall(span: unknown): ShadowCall | undefined {
  const custom = dig(span, 'custom');
  const decision = dig(custom, 'mcp.policy.decision');
  const timestamp = dig(span, 'start_timestamp');
  const start = typeof timestamp === 'string' ? Date.parse(timestamp) : Number.NaN;
  if (!DECISIONS.includes(decision as Decision) || Number.isNaN(start))
    return undefined;
  const operation = dig(custom, 'mcp.operation') ?? dig(custom, 'mcp.tool');
  // Only an absent label is unknown; any value the Worker never writes,
  // including a non-string, makes the span unreadable.
  const outcome = dig(custom, 'mcp.outcome');
  const profiles = dig(custom, 'mcp.policy.profiles');
  if (
    (outcome !== undefined &&
      (typeof outcome !== 'string' || !OUTCOMES.has(outcome))) ||
    (profiles !== undefined && typeof profiles !== 'string')
  )
    return undefined;
  return {
    start,
    operation: typeof operation === 'string' ? operation : 'unknown',
    decision: decision as Decision,
    outcome: outcome ?? 'unknown',
    profiles: profiles ?? 'none',
  };
}

function counts(calls: readonly ShadowCall[]) {
  let succeeded = 0;
  let falseBlocks = 0;
  let unmeasured = 0;
  for (const call of calls) {
    // A span without an outcome cannot show the call failed. A deny or
    // confirm on one counts as a false block; an allow on one is unmeasured
    // and counts toward neither the rate nor the minimum, so missing
    // outcomes only ever count against the gate.
    const blocked = call.decision !== 'allow';
    if (call.outcome === 'unknown' && !blocked) unmeasured++;
    if (call.outcome !== 'ok' && !(call.outcome === 'unknown' && blocked))
      continue;
    succeeded++;
    if (blocked) falseBlocks++;
  }
  return {
    calls: calls.length,
    unmeasured,
    succeeded,
    falseBlocks,
    falseBlockRate: succeeded ? falseBlocks / succeeded : null,
  };
}

/**
 * A false block is a shadow `deny` or `confirm` on a call that would
 * otherwise succeed: enforce would have refused it. The rate is over those
 * calls. The window is the time between the first and last shadow call, so
 * a mode switched on mid-query does not count as observed; `activeDays`
 * shows how many UTC days in it had calls. Only measured calls set the
 * window, and the last must be within a day of `now`. Every call must have
 * been decided by `revision`, the profiles enforce will use, and no matched
 * span may be `malformed` (unreadable as a shadow call).
 */
export function shadowReport(
  environment: string,
  calls: readonly ShadowCall[],
  {
    now = Date.now(),
    revision,
    malformed = 0,
  }: { now?: number; revision?: string; malformed?: number } = {}
) {
  let first = Number.POSITIVE_INFINITY;
  let last = Number.NEGATIVE_INFINITY;
  // Maps: labels come from spans, and a label like `__proto__` must count.
  const profiles = new Map<string, number>();
  const days = new Set<number>();
  const outcomes: Record<Decision, Map<string, number>> = {
    allow: new Map(),
    confirm: new Map(),
    deny: new Map(),
  };
  const byOperation = new Map<string, ShadowCall[]>();
  for (const call of calls) {
    if (call.outcome !== 'unknown' || call.decision !== 'allow') {
      first = Math.min(first, call.start);
      last = Math.max(last, call.start);
      days.add(Math.floor(call.start / DAY_MS));
    }
    profiles.set(call.profiles, (profiles.get(call.profiles) ?? 0) + 1);
    const row = outcomes[call.decision];
    row.set(call.outcome, (row.get(call.outcome) ?? 0) + 1);
    const group = byOperation.get(call.operation);
    if (group) group.push(call);
    else byOperation.set(call.operation, [call]);
  }
  const measured = days.size > 0;
  const span = measured ? (last - first) / DAY_MS : 0;

  const total = counts(calls);
  const unmet = [
    ...(total.calls - total.unmeasured < GATE.minCalls ? ['calls'] : []),
    ...(span < GATE.minDays ? ['days'] : []),
    ...(total.falseBlockRate === null ||
    total.falseBlockRate > GATE.maxFalseBlockRate
      ? ['falseBlockRate']
      : []),
    ...(revision === undefined || calls.some((call) => call.profiles !== revision)
      ? ['profiles']
      : []),
    ...(measured && now - last > DAY_MS ? ['stale'] : []),
    ...(malformed ? ['malformed'] : []),
  ];
  return {
    version: 1,
    environment,
    query: shadowQuery(environment),
    revision: revision ?? null,
    window: {
      first: measured ? new Date(first).toISOString() : null,
      last: measured ? new Date(last).toISOString() : null,
      // Rounded down, so a window short of the gate never prints as long enough.
      days: Math.floor(span * 100) / 100,
      activeDays: days.size,
    },
    ...total,
    malformed,
    profiles: Object.fromEntries(profiles),
    outcomes: {
      allow: Object.fromEntries(outcomes.allow),
      confirm: Object.fromEntries(outcomes.confirm),
      deny: Object.fromEntries(outcomes.deny),
    },
    operations: [...byOperation]
      .map(([operation, group]) => ({
        operation,
        ...counts(group),
        decisions: Object.fromEntries(
          DECISIONS.map((decision) => [
            decision,
            group.filter((call) => call.decision === decision).length,
          ])
        ),
      }))
      .sort(
        (a, b) =>
          b.falseBlocks - a.falseBlocks ||
          b.calls - a.calls ||
          a.operation.localeCompare(b.operation)
      ),
    gate: { ...GATE, met: unmet.length === 0, unmet },
  };
}

type Keys = { apiKey: string; appKey: string; site: string };
type Send = (url: string, init: RequestInit) => Promise<Response>;
type Page = {
  data?: { attributes?: unknown }[];
  meta?: { page?: { after?: string }; status?: string; warnings?: unknown[] };
};

/** Every span matching `query` in the window, oldest first. */
export async function searchSpans(
  query: string,
  since: string,
  until: string,
  keys: Keys,
  send: Send = fetch
) {
  const spans: unknown[] = [];
  const seen = new Set<string>();
  let cursor: string | undefined;
  do {
    const body = JSON.stringify({
      data: {
        type: 'search_request',
        attributes: {
          filter: { query, from: since, to: until },
          page: { limit: PAGE_LIMIT, ...(cursor ? { cursor } : {}) },
          sort: 'timestamp',
        },
      },
    });
    const page = await post(
      `https://api.${keys.site}/api/v2/spans/events/search`,
      body,
      keys,
      send
    );
    // A timed-out, warned or malformed page may hold only part of the window.
    if (
      page.meta?.status !== 'done' ||
      page.meta.warnings?.length ||
      !Array.isArray(page.data)
    )
      throw new Error('Datadog span search returned an incomplete page');
    for (const span of page.data) spans.push(span.attributes);
    cursor = page.meta?.page?.after;
    if (cursor !== undefined) {
      if (seen.has(cursor))
        throw new Error('Datadog span search repeated a page cursor');
      seen.add(cursor);
    }
  } while (cursor);
  return spans;
}

async function post(
  url: string,
  body: string,
  keys: Keys,
  send: Send
): Promise<Page> {
  for (let attempt = 0; ; attempt++) {
    const response = await send(url, {
      method: 'POST',
      headers: {
        'content-type': 'application/json',
        'dd-api-key': keys.apiKey,
        'dd-application-key': keys.appKey,
      },
      body,
      signal: AbortSignal.timeout(REQUEST_TIMEOUT_MS),
    });
    if (response.ok) {
      try {
        return (await response.json()) as Page;
      } catch {
        // Discard parsing details; they can quote the response body.
        throw new Error('Datadog span search returned invalid JSON');
      }
    }
    if (response.status !== 429 || attempt === RATE_LIMIT_RETRIES)
      throw new Error(`Datadog span search failed: HTTP ${response.status}`);
    const reset = Number(
      response.headers.get('x-ratelimit-reset') ??
        response.headers.get('retry-after')
    );
    const seconds = (Number.isFinite(reset) && reset > 0 ? reset : 1) + 1;
    console.error(`Datadog rate limit; retrying in ${seconds}s`);
    await sleep(seconds * 1000);
  }
}

function option(args: string[], name: string) {
  const index = args.indexOf(name);
  if (index === -1) return undefined;
  const value = args[index + 1];
  if (value === undefined || Number.isNaN(Date.parse(value)))
    throw new Error(`${name} expects an ISO timestamp`);
  return new Date(value).toISOString();
}

async function main(args: string[]) {
  const [env, ...rest] = args;
  if (env !== 'dev' && env !== 'prod')
    throw new Error(
      'Usage: shadow-report <dev|prod> [--since <ISO>] [--until <ISO>]'
    );
  for (let i = 0; i < rest.length; i += 2)
    if (rest[i] !== '--since' && rest[i] !== '--until')
      throw new Error(`Unknown argument ${rest[i]}`);
  const apiKey = process.env.DD_API_KEY;
  const appKey = process.env.DD_APP_KEY;
  if (!apiKey || !appKey)
    throw new Error('Needs DD_API_KEY and DD_APP_KEY in the environment');
  const until = option(rest, '--until') ?? new Date().toISOString();
  const since =
    option(rest, '--since') ??
    new Date(Date.parse(until) - LOOKBACK_DAYS * DAY_MS).toISOString();

  const profiles = process.env.EFFECT_POLICY_PROFILES;
  const revision = profiles
    ? profilesRevision(PROFILES.parse(profiles))
    : undefined;
  const environment = readConfig({ env }).vars.ENVIRONMENT;
  if (typeof environment !== 'string')
    throw new Error(`wrangler.jsonc has no ENVIRONMENT for ${env}`);
  const spans = await searchSpans(shadowQuery(environment), since, until, {
    apiKey,
    appKey,
    site: process.env.DD_SITE ?? 'us5.datadoghq.com',
  });
  const calls = spans.flatMap((span) => shadowCall(span) ?? []);
  const report = shadowReport(environment, calls, {
    revision,
    malformed: spans.length - calls.length,
  });
  console.log(JSON.stringify({ ...report, since, until }, null, 2));
  if (!report.gate.met) process.exitCode = 1;
}

if (import.meta.main) await main(process.argv.slice(2));
