import type { AgentSessionResponse } from '@service-agent-harness/generated/schemas';
import { render } from '@solidjs/testing-library';
import { beforeEach, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
  session: undefined as unknown,
  runsPersonalBot: false,
  ownBot: undefined as { id: string } | undefined,
}));

vi.mock('@core/context/user', () => ({ useUserId: () => () => 'me' }));
vi.mock('@app/features/bot-profile/queries/bot', () => ({
  useOwnPersonalBot: () => () => mocks.ownBot,
}));
vi.mock('@queries/agent-session/session', () => ({
  useAgentSessionExternalUrlQuery: () => ({ isSuccess: false }),
}));
vi.mock('@queries/agent-session/subscription', () => ({
  useAgentSessionSubscription: () => undefined,
}));
vi.mock('@queries/agent-session/tool-approvals', () => ({
  answerAgentSessionToolApproval: vi.fn(),
}));
vi.mock('@core/agent-session/AgentSession', () => ({ AgentSession: {} }));
vi.mock('@app/observability/flow', () => ({ usePending: () => undefined }));
vi.mock('./context/resolve-session-id', () => ({
  resolveSessionId: () => ({
    sessionId: () => 'session',
    pending: () => false,
    failed: () => false,
    error: () => undefined,
    retry: () => undefined,
    pendingPrompt: () => undefined,
    initialInput: () => undefined,
    acquired: () => undefined,
  }),
}));
vi.mock('./context/create-queue-controller', () => ({
  createQueueController: () => ({
    entries: () => [],
    waiting: () => [],
    steer: vi.fn(),
  }),
}));
vi.mock('./context/create-agent-session', () => ({
  createAgentSession: () => ({
    session: () => mocks.session,
    bot: () => undefined,
    runsPersonalBot: () => mocks.runsPersonalBot,
    metadata: () => ({ model: 'openai/chosen-by-rox', turn: 'idle' }),
    messages: () => [],
    loadFailed: () => false,
    accessDenied: () => false,
    retry: vi.fn(),
    issue: vi.fn(),
    selectModel: vi.fn(),
    expect: vi.fn(),
    retract: vi.fn(),
    applySnapshot: vi.fn(),
  }),
}));

import { AgentSessionProvider } from './agent-session-provider';
import {
  type AgentSessionState,
  useAgentSession,
} from './context/AgentSessionContext';

const session = (change: Partial<AgentSessionResponse>) => ({
  id: 'session',
  ownerId: 'ada',
  canEdit: true,
  ...change,
});

function open(): AgentSessionState {
  let state: AgentSessionState | undefined;
  const Read = () => {
    state = useAgentSession();
    return null;
  };
  render(() => (
    <AgentSessionProvider blockId="session">
      <Read />
    </AgentSessionProvider>
  ));
  if (!state) throw new Error('no session');
  return state;
}

beforeEach(() => {
  mocks.session = session({});
  mocks.runsPersonalBot = false;
  mocks.ownBot = undefined;
});

it('leaves somebody else’s personal bot to its owner', () => {
  mocks.runsPersonalBot = true;
  const state = open();
  expect(state.ownerOnly()).toBe(true);
  expect(state.interactions.canAnswer()).toBe(false);
  // Giving up a held call only stops the bot.
  expect(state.toolApprovals.canCancel()).toBe(true);
});

it('lets an editor drive any other agent', () => {
  const state = open();
  expect(state.ownerOnly()).toBe(false);
  expect(state.interactions.canAnswer()).toBe(true);
  expect(state.shownModel()).toBe('openai/chosen-by-rox');
});

it('lets the owner drive their own bot', () => {
  mocks.session = session({ ownerId: 'me' });
  mocks.ownBot = { id: 'bot' };
  const state = open();
  expect(state.ownerOnly()).toBe(false);
  expect(state.interactions.canAnswer()).toBe(true);
});

it('is plainly view-only to someone who may not even stop the bot', () => {
  mocks.session = session({ canEdit: false });
  mocks.runsPersonalBot = true;
  expect(open().ownerOnly()).toBe(false);
});

it.each([
  ['the viewer’s own', () => (mocks.ownBot = { id: 'bot' })],
  ['somebody else’s', () => (mocks.runsPersonalBot = true)],
])('names no model for a personal bot: %s', (_, make) => {
  make();
  expect(open().shownModel()).toBeUndefined();
});
