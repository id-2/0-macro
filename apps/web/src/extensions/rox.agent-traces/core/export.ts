// Redacted OTLP/JSON and self-contained HTML snapshot exporters for `rox.agent-traces`.
//
// Ported from charpeni/bb-plugins `plugins/agent-traces/otlp.ts` and `snapshot.ts`
// at commit 3857b64acb859ac7d4d3273a753af83d731ba1ce (MIT, Copyright (c) 2026 Nicolas Charpentier).
// Changes for Rox:
// - Added mandatory secret scrubbing (`scrubText`) over every field before emitting OTLP JSON or HTML.
// - Replaced `bb.*` resource/scope attributes with `rox.*` / `rox.agent-traces`.
// - Added `includeArguments` option (false by default); even when true, every value is scrubbed.

import {
  isToolCall,
  laneBreakdown,
  PHASES,
  type Phase,
  turnStats,
} from './breakdown';
import { scrubText } from './redact';
import {
  formatDuration,
  formatTokens,
  type SessionInfo,
  type Span,
  type Turn,
} from './trace';

type AnyValue =
  | { stringValue: string }
  | { intValue: string }
  | { boolValue: boolean };

interface Attribute {
  readonly key: string;
  readonly value: AnyValue;
}

export interface OtlpSpan {
  readonly traceId: string;
  readonly spanId: string;
  readonly parentSpanId?: string;
  readonly name: string;
  readonly kind: number;
  readonly startTimeUnixNano: string;
  readonly endTimeUnixNano: string;
  readonly attributes: Attribute[];
  readonly status: { readonly code: number; readonly message?: string };
}

export interface OtlpTraces {
  readonly resourceSpans: Array<{
    readonly resource: { readonly attributes: Attribute[] };
    readonly scopeSpans: Array<{
      readonly scope: { readonly name: string; readonly version: string };
      readonly spans: OtlpSpan[];
    }>;
  }>;
}

export interface ExportOptions {
  readonly extraPatterns?: readonly RegExp[];
  readonly includeArguments?: boolean;
}

const SPAN_KIND_INTERNAL = 1;
const STATUS_UNSET = 0;
const STATUS_ERROR = 2;
const MAX_ATTRIBUTE = 1_000;

function hash32(input: string, seed: number): number {
  let hash = (0x811c9dc5 ^ seed) >>> 0;
  for (let index = 0; index < input.length; index++) {
    hash ^= input.charCodeAt(index);
    hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  hash ^= hash >>> 15;
  hash = Math.imul(hash, 0x2c1b3c6d) >>> 0;
  return (hash ^ (hash >>> 12)) >>> 0;
}

export function hexId(input: string, bytes: 8 | 16): string {
  let id = '';
  for (let word = 0; word < bytes / 4; word++) {
    id += hash32(input, word * 0x9e3779b9)
      .toString(16)
      .padStart(8, '0');
  }
  return /^0+$/.test(id) ? `${id.slice(0, -1)}1` : id;
}

function nanos(ms: number): string {
  return `${Math.round(ms)}000000`;
}

function attributes(
  values: Record<string, string | number | boolean | null | undefined>,
  extraPatterns: readonly RegExp[]
): Attribute[] {
  return Object.entries(values).flatMap(([key, value]): Attribute[] => {
    if (value === null || value === undefined || value === '') return [];
    if (typeof value === 'boolean')
      return [{ key, value: { boolValue: value } }];
    if (typeof value === 'number')
      return [{ key, value: { intValue: String(Math.round(value)) } }];
    const clean = scrubText(value, extraPatterns).text.slice(0, MAX_ATTRIBUTE);
    return [{ key, value: { stringValue: clean } }];
  });
}

function spanName(span: Span, extraPatterns: readonly RegExp[]): string {
  const cleanName = scrubText(span.name, extraPatterns).text;
  switch (span.kind) {
    case 'subagent':
    case 'thread':
      return `invoke_agent ${cleanName}`;
    case 'waiting':
      return `wait ${cleanName}`;
    case 'startup':
    case 'compaction':
    case 'error':
      return cleanName;
    default:
      return `execute_tool ${cleanName}`;
  }
}

export function toOtlp(
  session: Pick<SessionInfo, 'id' | 'title' | 'projectId' | 'providerId'>,
  turns: readonly Turn[],
  now: number,
  version: string,
  options: ExportOptions = {}
): OtlpTraces {
  const extra = options.extraPatterns ?? [];
  const includeArgs = options.includeArguments ?? false;
  const spans: OtlpSpan[] = [];

  for (const turn of turns) {
    const traceId = hexId(`${session.id}/${turn.id}`, 16);
    const spanId = (key: string) => hexId(`${session.id}/${turn.id}/${key}`, 8);
    const rootId = spanId('turn');
    const turnEnd = turn.end ?? Math.max(now, turn.start);

    spans.push({
      traceId,
      spanId: rootId,
      name: `turn #${turn.index}`,
      kind: SPAN_KIND_INTERNAL,
      startTimeUnixNano: nanos(turn.start),
      endTimeUnixNano: nanos(turnEnd),
      attributes: attributes(
        {
          'gen_ai.operation.name': 'invoke_agent',
          'rox.turn.id': turn.id,
          'rox.turn.index': turn.index,
          'rox.turn.prompt': turn.prompt,
          'rox.turn.status': turn.status,
        },
        extra
      ),
      status:
        turn.status === 'failed'
          ? { code: STATUS_ERROR, message: 'turn failed' }
          : { code: STATUS_UNSET },
    });

    for (const segment of laneBreakdown(turn, null, now).segments) {
      if (
        segment.phase !== 'thinking' &&
        segment.phase !== 'writing' &&
        segment.phase !== 'model'
      ) {
        continue;
      }
      spans.push({
        traceId,
        spanId: spanId(`phase:${segment.start}`),
        parentSpanId: rootId,
        name: `chat ${segment.phase}`,
        kind: SPAN_KIND_INTERNAL,
        startTimeUnixNano: nanos(segment.start),
        endTimeUnixNano: nanos(segment.end),
        attributes: attributes(
          {
            'gen_ai.operation.name': 'chat',
            'rox.phase': segment.phase,
            'rox.inferred': true,
          },
          extra
        ),
        status: { code: STATUS_UNSET },
      });
    }

    for (const span of turn.spans) {
      const isTool = isToolCall(span);
      const isAgent = span.kind === 'subagent' || span.kind === 'thread';
      const cleanDetail = scrubText(span.detail, extra).text;
      const cleanErr = span.error
        ? scrubText(span.error, extra).text
        : undefined;
      spans.push({
        traceId,
        spanId: spanId(span.id),
        parentSpanId: span.parentId ? spanId(span.parentId) : rootId,
        name: spanName(span, extra),
        kind: SPAN_KIND_INTERNAL,
        startTimeUnixNano: nanos(span.start),
        endTimeUnixNano: nanos(span.end ?? Math.max(now, span.start)),
        attributes: attributes(
          {
            'gen_ai.operation.name': isTool
              ? 'execute_tool'
              : isAgent
                ? 'invoke_agent'
                : undefined,
            'gen_ai.tool.name': isTool ? span.name : undefined,
            'gen_ai.agent.name': isAgent ? span.name : undefined,
            'process.command_line':
              span.kind === 'command' && includeArgs ? cleanDetail : undefined,
            'process.exit.code': span.exitCode ?? undefined,
            'rox.span.kind': span.kind,
            'rox.span.detail':
              includeArgs || span.kind !== 'command' ? cleanDetail : undefined,
            'rox.span.background': span.background || undefined,
            'rox.span.running':
              span.end === null && now > span.start ? true : undefined,
            'rox.subagent.tokens': span.tokens ?? undefined,
          },
          extra
        ),
        status:
          span.status === 'failed'
            ? { code: STATUS_ERROR, message: cleanErr ?? 'failed' }
            : { code: STATUS_UNSET },
      });
    }
  }

  return {
    resourceSpans: [
      {
        resource: {
          attributes: attributes(
            {
              'service.name': 'rox',
              'rox.session.id': session.id,
              'rox.session.title': session.title,
              'rox.project.id': session.projectId,
              'rox.provider.id': session.providerId,
            },
            extra
          ),
        },
        scopeSpans: [{ scope: { name: 'rox.agent-traces', version }, spans }],
      },
    ],
  };
}

function escapeHtml(value: string): string {
  return value
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

const percent = (value: number) => `${value.toFixed(3)}%`;

export function turnSnapshotHtml(
  session: { title: string },
  turn: Turn,
  now: number,
  generatedAt: number,
  phaseLabels: Readonly<Record<Phase, string>>,
  options: ExportOptions = {}
): string {
  const extra = options.extraPatterns ?? [];
  const stats = turnStats(turn, now);
  const start = turn.start;
  const end = turn.end ?? Math.max(now, start);
  const total = Math.max(1, end - start);
  const x = (at: number) =>
    (100 * (Math.min(Math.max(at, start), end) - start)) / total;

  const cleanSessionTitle = scrubText(session.title, extra).text;
  const cleanPrompt = scrubText(turn.prompt, extra).text;

  const children = new Map<string | null, Span[]>();
  for (const span of turn.spans) {
    const list = children.get(span.parentId) ?? [];
    list.push(span);
    children.set(span.parentId, list);
  }

  const rows: string[] = [];
  const visit = (lane: string | null, depth: number) => {
    for (const span of children.get(lane) ?? []) {
      const spanEnd = span.end ?? end;
      const duration = spanEnd - span.start;
      const cleanName = scrubText(span.name, extra).text;
      const cleanDetail = scrubText(span.detail, extra).text;
      const cleanError = span.error ? scrubText(span.error, extra).text : '';
      const extraParts = [
        span.tokens !== null ? `${formatTokens(span.tokens)} tok` : '',
        span.exitCode !== null && span.exitCode !== 0
          ? `exit ${span.exitCode}`
          : '',
      ].filter(Boolean);
      const label = [formatDuration(duration), ...extraParts].join(' · ');
      const title = [cleanName, cleanDetail, cleanError]
        .filter(Boolean)
        .join('\n');
      rows.push(
        `<div class="row" title="${escapeHtml(title)}"><div class="name" style="padding-left:${depth * 14}px"><b>${escapeHtml(cleanName)}</b> <span>${escapeHtml(cleanDetail.split('\n')[0] ?? '')}</span></div><div class="track"><i class="bar ${span.status === 'failed' ? 'failed' : `k-${span.kind}`}" style="left:${percent(x(span.start))};width:max(2px,${percent(x(spanEnd) - x(span.start))})"></i><em style="left:calc(${percent(x(spanEnd))} + 6px)">${escapeHtml(label)}</em></div></div>`
      );
      if (span.kind === 'subagent' || span.kind === 'thread')
        visit(span.id, depth + 1);
    }
  };
  visit(null, 1);

  const legend = PHASES.filter((phase) => stats.phases[phase] > 0)
    .map((phase) => {
      const share = Math.round(
        (100 * stats.phases[phase]) / Math.max(1, stats.durationMs)
      );
      return `<span>${escapeHtml(phaseLabels[phase])} ${share}% · ${formatDuration(stats.phases[phase])}</span>`;
    })
    .join(' ');

  return `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>${escapeHtml(`Turn #${turn.index} · ${cleanSessionTitle}`)}</title></head>
<body>
<h1>${escapeHtml(`Turn #${turn.index} · ${cleanSessionTitle}`)}</h1>
<p>${escapeHtml(cleanPrompt)}</p>
<div class="legend">${legend}</div>
${rows.join('\n')}
<footer>Started ${new Date(start).toISOString()} · exported ${new Date(generatedAt).toISOString()} by rox.agent-traces</footer>
</body></html>`;
}
