import type { RoxStage } from '@core/rox-activity';
import type { AgentSessionLogEvent } from '@queries/agent-session/realtime-protocol';
import type {
  FoldedMessage,
  FoldedStreamEvent,
  TurnState,
} from '@service-agent-fold/generated/types';
import type { AgentSessionLogEntryDto } from '@service-agent-harness/generated/schemas';

// A confirmed row can arrive on both transports as a session opens or closes.
// Keep just its durable cursor, never input, output or transcript data.
const CURSORS = new Map<string, { id: string; at: number }>();

export function resetSessionStageCursors(): void {
  CURSORS.clear();
}

function acceptRow(sessionId: string, row: AgentSessionLogEntryDto): boolean {
  if (typeof row.createdAt !== 'string' || typeof row.id !== 'string')
    return false;
  const at = Date.parse(row.createdAt);
  if (!Number.isFinite(at) || !row.id) return false;
  // PostgreSQL timestamps have up to three more fractional digits than Date.
  const micros = row.createdAt.match(/\.\d{3}(\d{1,3})/)?.[1] ?? '';
  const time = at * 1000 + Number(micros.padEnd(3, '0'));
  const prior = CURSORS.get(sessionId);
  if (
    prior &&
    (prior.id === row.id ||
      time < prior.at ||
      (time === prior.at && row.id <= prior.id))
  ) {
    return false;
  }

  CURSORS.delete(sessionId);
  CURSORS.set(sessionId, { id: row.id, at: time });
  if (CURSORS.size > 512) {
    const oldest = CURSORS.keys().next().value;
    if (oldest !== undefined) CURSORS.delete(oldest);
  }
  return true;
}

function toolStage(kind: unknown, name: string, command?: unknown): RoxStage {
  if (name === 'ReadMemory') return 'memory';
  if (
    kind === 'subagent' ||
    ['Subagent', 'Agent', 'DispatchCodingAgent', 'CreateAgentSession'].includes(
      name
    )
  )
    return 'delegating';
  if (name === 'PlanExtensionChange' || name === 'TodoWrite') return 'planning';
  if (['PreviewMerge', 'ReadExtensionHealth', 'GetReview'].includes(name))
    return 'verifying';
  if (kind === 'terminal' || kind === 'execute') {
    // Only classify explicit test runners in structured tool invocations.
    if (
      typeof command === 'string' &&
      /^\s*(?:cargo (?:check|test|clippy)|(?:bun|npm|pnpm|yarn) (?:run )?(?:check|test|lint|typecheck)|pytest|vitest|go test|just check)(?:\s|$)/.test(
        command
      )
    )
      return 'verifying';
    return 'computing';
  }
  if (name === 'ExecuteCode' || name === 'CalculateSpreadsheet')
    return 'computing';
  if (
    kind === 'search' ||
    [
      'ContentSearch',
      'NameSearch',
      'WebSearch',
      'SearchTools',
      'ToolSearch',
      'SearchSkills',
    ].includes(name)
  )
    return 'searching';
  if (
    kind === 'read' ||
    kind === 'fetch' ||
    name.startsWith('Read') ||
    name === 'WebFetch'
  )
    return 'reading';
  if (kind === 'think') return 'thinking';
  return 'tool';
}

function stopStage(reason: unknown): RoxStage {
  if (reason === 'end_turn') return 'done';
  if (reason === 'cancelled') return 'cancelled';
  if (
    reason === 'failed' ||
    reason === 'max_tokens' ||
    reason === 'max_turn_requests' ||
    reason === 'refusal'
  )
    return 'error';
  return 'idle';
}

function replyStage(message: FoldedMessage): RoxStage {
  if (message.phase === 'waiting') return 'approval';
  if (message.phase === 'writing') return 'writing';
  const part = message.parts.at(-1);
  if (part?.kind === 'plan') return 'planning';
  if (message.phase !== 'working') return 'thinking';
  const call = message.parts.findLast((p) => p.kind === 'tool_use');
  if (call?.kind !== 'tool_use') return 'tool';
  const name = call.name.kind === 'mcp' ? call.name.tool : call.name.name;
  return toolStage(call.detail.kind, name, call.detail.command);
}

/** Open sessions already run the typed fold. Ignore old, completed history. */
export function stageFromSessionFold(
  id: string,
  turn: TurnState,
  events: readonly FoldedStreamEvent[],
  rows: readonly AgentSessionLogEntryDto[],
  snapshot: boolean
): RoxStage | undefined {
  const row = rows.at(-1);
  if (row && !acceptRow(id, row)) return;
  if (turn === 'blocked') return 'approval';
  if (turn === 'stopping') return;
  if (turn === 'starting') return 'thinking';

  const tail = events.findLast((event) => event.kind !== 'metadata');
  const message =
    tail?.kind === 'replace' ? tail.messages.at(-1) : tail?.message;
  const reply = message?.author?.kind === 'agent' ? message : undefined;
  if (turn === 'running') {
    if (!reply) return 'thinking';
    if (reply.stop) return;
    return replyStage(reply);
  }
  // A replaced cache snapshot or a retracted optimistic prompt is not a
  // newly delivered result. Both can contain an earlier turn's stop reason.
  if (snapshot || !row) return 'idle';
  if (turn === 'failed') return 'error';
  if (turn === 'disconnected') return 'idle';
  return stopStage(reply?.stop?.kind);
}

function record(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object';
}

/** For unopened sessions use the server's turn projection. Inspect only ACP
 * discriminants to refine a live step, never prompt, prose or activity labels. */
function frameStage(row: AgentSessionLogEntryDto): RoxStage | undefined {
  const { content } = row;
  if (!record(content) || content.type !== 'acp') return;
  if (row.direction === 'to_runtime' && content.method === 'session/prompt')
    return 'thinking';
  if (row.direction !== 'to_server') return;
  if (record(content.result) && typeof content.result.stopReason === 'string')
    return stopStage(content.result.stopReason);
  if (content.method !== 'session/update' || !record(content.params)) return;
  const update = content.params.update;
  if (!record(update)) return;
  if (update.sessionUpdate === 'agent_message_chunk') return 'writing';
  if (update.sessionUpdate === 'agent_thought_chunk') return 'thinking';
  if (update.sessionUpdate === 'plan') return 'planning';
  if (
    update.sessionUpdate !== 'tool_call' &&
    update.sessionUpdate !== 'tool_call_update'
  )
    return;
  if (update.status === 'completed' || update.status === 'failed')
    return 'thinking';
  const meta = record(update._meta) ? update._meta : {};
  const owner = meta.macro ?? meta.claudeCode;
  const tool = record(owner) ? owner.toolName : undefined;
  if (update.sessionUpdate === 'tool_call_update' && !tool && !update.kind)
    return;
  const name = typeof tool === 'string' ? tool.replace(/^mcp__.+?__/, '') : '';
  return toolStage(
    update.kind,
    name,
    record(update.rawInput) ? update.rawInput.command : undefined
  );
}

function isOutcome(stage: RoxStage | undefined): boolean {
  return stage === 'done' || stage === 'cancelled' || stage === 'error';
}

export function stageFromBackgroundLog(
  event: AgentSessionLogEvent,
  current?: RoxStage
): RoxStage | undefined {
  const { agentSessionId: id, turnState: turn, entries } = event;
  // One-off patches (e.g. a result edited after a turn) have no projection.
  // They cannot reopen the turn or supersede its result.
  if (!id || turn == null || !Array.isArray(entries)) return;
  const row = entries.at(-1);
  if (!row || !acceptRow(id, row)) return;
  if (turn === 'blocked') return 'approval';
  if (turn === 'failed') return 'error';
  if (turn === 'disconnected') return 'idle';
  if (turn === 'stopping') return;
  if (turn === 'starting') return 'thinking';
  for (let i = entries.length - 1; i >= 0; i--) {
    const entry = entries[i];
    if (!entry) continue;
    const stage = frameStage(entry);
    if (!stage || stage === 'idle') continue;
    if (turn === 'idle' && !isOutcome(stage)) continue;
    if (turn === 'running' && isOutcome(stage)) continue;
    return stage;
  }
  // Idle without a stop reason still ends work. Metadata after a result
  // must leave its short badge to expire on the original schedule.
  if (turn === 'idle') return isOutcome(current) ? undefined : 'idle';
  // A permission response can resume a turn with a bare ACP result. Keep
  // an active tool on metadata, but retire the previous wait or result.
  if (
    !current ||
    current === 'idle' ||
    current === 'queued' ||
    current === 'approval' ||
    current === 'paused' ||
    isOutcome(current)
  )
    return 'thinking';
  return current;
}
