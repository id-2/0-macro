import {
  clearRoxActivity,
  publishRoxStage,
  roxOverview,
  roxSessionStage,
} from '@core/rox-activity';
import type { FoldedMessage } from '@service-agent-fold/generated/types';
import type { AgentSessionLogEntryDto } from '@service-agent-harness/generated/schemas';
import { describe, expect, it } from 'vitest';
import { stageFromBackgroundLog, stageFromSessionFold } from './rox-stage';
import { publishSessionActivity, useSessionActivity } from './session-activity';
import { publishSessionTurn } from './session-turn';

describe('session activity line', () => {
  it('follows the newest line and drops it when the server clears it', () => {
    const line = useSessionActivity(() => 'cleared');

    publishSessionActivity('cleared', 'Reading files…');
    expect(line()).toBe('Reading files…');
    publishSessionActivity('cleared', 'Searching your workspace…');
    expect(line()).toBe('Searching your workspace…');
    publishSessionActivity('cleared', null);
    expect(line()).toBeUndefined();
  });

  it('drops the line when the turn settles, even without a server clear', () => {
    const line = useSessionActivity(() => 'settled');
    publishSessionTurn('settled', 'running');
    publishSessionActivity('settled', 'Running tests…');

    publishSessionTurn('settled', 'idle');

    expect(line()).toBeUndefined();
  });

  it('keeps the line while the turn is still working', () => {
    const line = useSessionActivity(() => 'working');
    publishSessionTurn('working', 'starting');
    publishSessionActivity('working', 'Running tests…');

    publishSessionTurn('working', 'running');

    expect(line()).toBe('Running tests…');
  });
});

describe('Rox session indicator', () => {
  it('reconciles a bare permission response and terminal metadata with the current turn', () => {
    const agentSessionId = 'background-permission';
    const permission: AgentSessionLogEntryDto = {
      id: 'a',
      createdAt: '2026-10-21T00:00:01Z',
      direction: 'to_runtime',
      content: {
        type: 'acp',
        jsonrpc: '2.0',
        id: 'permission',
        result: { outcome: { outcome: 'selected', optionId: 'allow_once' } },
      },
    };
    const metadata = (id: string): AgentSessionLogEntryDto => ({
      id,
      createdAt: '2026-10-21T00:00:02Z',
      direction: 'to_server',
      content: {
        type: 'acp',
        method: 'session/update',
        params: {
          sessionId: agentSessionId,
          update: { sessionUpdate: 'usage_update', used: 12, size: 128000 },
        },
      },
    });
    const apply = (
      entry: AgentSessionLogEntryDto,
      turnState: 'running' | 'idle'
    ) => {
      const stage = stageFromBackgroundLog(
        { agentSessionId, turnState, entries: [entry] },
        roxSessionStage(agentSessionId)
      );
      if (stage) publishRoxStage(agentSessionId, stage);
    };
    try {
      publishRoxStage(agentSessionId, 'approval');
      apply(permission, 'running');
      expect(roxOverview().stage).toBe('thinking');
      publishRoxStage(agentSessionId, 'searching');
      apply(metadata('b'), 'running');
      expect(roxOverview().stage).toBe('searching');
      apply(metadata('c'), 'idle');
      expect(roxOverview().stage).toBe('idle');
      publishRoxStage(agentSessionId, 'done');
      apply(metadata('d'), 'idle');
      expect(roxOverview().stage).toBe('done');
    } finally {
      clearRoxActivity();
    }
  });

  it('keeps a blocked turn over late tool output and ignores stale gateway deliveries after the fold takes over', () => {
    const agentSessionId = 'hand-off';
    const opening: AgentSessionLogEntryDto = {
      id: 'b',
      createdAt: '2026-10-21T00:00:00.000001Z',
      direction: 'to_server',
      content: {
        type: 'acp',
        method: 'session/update',
        params: {
          sessionId: agentSessionId,
          update: {
            sessionUpdate: 'tool_call',
            toolCallId: '1',
            kind: 'other',
            status: 'pending',
            _meta: {
              claudeCode: { toolName: 'mcp__rox_internal__ReadMemory' },
            },
          },
        },
      },
    };
    const log = { agentSessionId, entries: [opening] };
    expect(stageFromBackgroundLog({ ...log, turnState: 'running' })).toBe(
      'memory'
    );
    expect(
      stageFromBackgroundLog({
        agentSessionId,
        turnState: null,
        entries: [
          { ...opening, id: 'later-patch', createdAt: '2026-10-21T00:00:59Z' },
        ],
      })
    ).toBeUndefined();
    const pending = {
      ...opening,
      id: 'c',
      createdAt: '2026-10-21T00:00:00.000002Z',
    };
    expect(
      stageFromBackgroundLog({
        agentSessionId,
        entries: [pending],
        turnState: 'blocked',
      })
    ).toBe('approval');

    const confirmed: AgentSessionLogEntryDto = {
      ...opening,
      id: 'a',
      createdAt: '2026-10-21T00:00:00.000003Z',
      content: { type: 'acp', result: { stopReason: 'cancelled' } },
    };
    const message: FoldedMessage = {
      agentSessionId,
      author: { kind: 'agent' },
      key: '3:agent',
      turn: 3,
      pending: false,
      postedAt: null,
      requestId: null,
      stop: { kind: 'cancelled' },
      parts: [{ kind: 'text', text: 'ReadMemory' }],
      phase: null,
      segments: [],
    };
    expect(
      stageFromSessionFold(
        agentSessionId,
        'idle',
        [{ kind: 'update', message }],
        [confirmed],
        false
      )
    ).toBe('cancelled');
    expect(
      stageFromBackgroundLog({ ...log, turnState: 'running' })
    ).toBeUndefined();
    expect(
      stageFromBackgroundLog({
        agentSessionId,
        entries: [confirmed],
        turnState: 'idle',
      })
    ).toBeUndefined();
  });

  it('never announces a previous result when opening a transcript or rolling back an optimistic send', () => {
    const agentSessionId = 'history';
    const message: FoldedMessage = {
      agentSessionId,
      author: { kind: 'agent' },
      key: '4:agent',
      turn: 4,
      pending: false,
      postedAt: null,
      requestId: null,
      stop: { kind: 'end_turn' },
      parts: [{ kind: 'text', text: 'Result' }],
      phase: null,
      segments: [],
    };
    const row: AgentSessionLogEntryDto = {
      id: 'd',
      createdAt: '2026-10-21T00:00:01Z',
      direction: 'to_server',
      content: { type: 'acp', result: { stopReason: 'end_turn' } },
    };
    expect(
      stageFromSessionFold(
        agentSessionId,
        'idle',
        [{ kind: 'replace', messages: [message] }],
        [row],
        true
      )
    ).toBe('idle');
    expect(
      stageFromSessionFold(
        agentSessionId,
        'idle',
        [{ kind: 'replace', messages: [message] }],
        [],
        false
      )
    ).toBe('idle');
    expect(
      stageFromSessionFold(
        agentSessionId,
        'idle',
        [{ kind: 'update', message }],
        [{ ...row, id: 'e' }],
        false
      )
    ).toBe('done');
  });

  it('uses the active tool of a folded reply and never treats command-like prose as a command', () => {
    const agentSessionId = 'tests';
    const message: FoldedMessage = {
      agentSessionId,
      author: { kind: 'agent' },
      key: '5:agent',
      turn: 5,
      pending: false,
      postedAt: null,
      requestId: null,
      stop: null,
      phase: 'working',
      segments: [],
      parts: [
        {
          kind: 'tool_use',
          id: 't1',
          name: { kind: 'native', name: 'Bash' },
          status: 'running',
          detail: {
            kind: 'terminal',
            command: 'cargo test --lib',
            output: null,
            exitCode: null,
          },
        },
      ],
    };
    expect(
      stageFromSessionFold(
        agentSessionId,
        'running',
        [{ kind: 'update', message }],
        [],
        false
      )
    ).toBe('verifying');
    const answer: FoldedMessage = {
      ...message,
      phase: 'writing',
      parts: [{ kind: 'text', text: 'cargo test --lib' }],
    };
    expect(
      stageFromSessionFold(
        agentSessionId,
        'running',
        [{ kind: 'update', message: answer }],
        [],
        false
      )
    ).toBe('writing');
    expect(
      stageFromSessionFold(
        agentSessionId,
        'blocked',
        [{ kind: 'update', message: answer }],
        [],
        false
      )
    ).toBe('approval');
  });

  it('uses the batch end state so a failed tool does not fail an ongoing turn', () => {
    const agentSessionId = 'recovery';
    const failure: AgentSessionLogEntryDto = {
      id: 'e',
      createdAt: '2026-10-21T00:00:02Z',
      direction: 'to_server',
      content: {
        type: 'acp',
        method: 'session/update',
        params: {
          sessionId: agentSessionId,
          update: {
            sessionUpdate: 'tool_call_update',
            toolCallId: 't',
            status: 'failed',
          },
        },
      },
    };
    const terminal: AgentSessionLogEntryDto = {
      ...failure,
      id: 'f',
      content: { type: 'acp', result: { stopReason: 'end_turn' } },
    };
    expect(
      stageFromBackgroundLog({
        agentSessionId,
        entries: [failure],
        turnState: 'running',
      })
    ).toBe('thinking');
    expect(
      stageFromBackgroundLog({
        agentSessionId,
        entries: [failure, terminal],
        turnState: 'idle',
      })
    ).toBe('done');
    expect(
      stageFromBackgroundLog({
        agentSessionId,
        entries: [{ ...failure, id: 'g' }],
        turnState: 'failed',
      })
    ).toBe('error');
  });
});
