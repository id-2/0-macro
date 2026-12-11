import type {
  AgentDefaultBody,
  AgentDefaultsBody,
} from '../../../generated/agent-harness/types.gen';
import { unwrap } from '../../utils';
import type { RoxClient } from '../../utils/client';
import { Agent } from './agent';

/** Where new conversations in one composer mode start. */
export type ConversationDefault = {
  /** The agent, which fixes where it runs; `undefined` is Macro's own agent. */
  agent: Agent | undefined;
  /**
   * A model id from the agent's catalog, or a release channel
   * (`channel:<id>`, e.g. `channel:opus`) that follows the line's newest
   * model; `undefined` follows the agent's own default.
   */
  model: string | undefined;
};

/** The caller's defaults for new conversations; `undefined` is none chosen for that mode. */
export type ConversationDefaults = {
  /** Where new chat conversations start. */
  chat: ConversationDefault | undefined;
  /** Where new coding conversations start. */
  code: ConversationDefault | undefined;
};

/** Macro's own agent, which has no bot of its own, on the wire. */
const ROX_AGENT_ID = 'macro';

function conversationDefaultFrom(
  client: RoxClient,
  body: AgentDefaultBody | null | undefined,
): ConversationDefault | undefined {
  if (!body) return undefined;
  return {
    agent:
      body.agentId === ROX_AGENT_ID
        ? undefined
        : Agent.byId(client, body.agentId),
    model: body.model ?? undefined,
  };
}

function conversationDefaultsFrom(
  client: RoxClient,
  body: AgentDefaultsBody,
): ConversationDefaults {
  return {
    chat: conversationDefaultFrom(client, body.chat),
    code: conversationDefaultFrom(client, body.code),
  };
}

function agentDefaultBody(
  value: ConversationDefault | undefined,
): AgentDefaultBody | null {
  if (!value) return null;
  return {
    agentId: value.agent?.id ?? ROX_AGENT_ID,
    model: value.model ?? null,
  };
}

/** The agent and model the caller's new conversations start on, per composer mode. */
export async function readConversationDefaults(
  client: RoxClient,
): Promise<ConversationDefaults> {
  const body = unwrap(await client.agentHarness.getAgentDefaults());
  return conversationDefaultsFrom(client, body);
}

/** Replace the agent and model the caller's new conversations start on. */
export async function writeConversationDefaults(
  client: RoxClient,
  defaults: ConversationDefaults,
): Promise<ConversationDefaults> {
  const body = unwrap(
    await client.agentHarness.putAgentDefaults({
      body: {
        chat: agentDefaultBody(defaults.chat),
        code: agentDefaultBody(defaults.code),
      },
    }),
  );
  return conversationDefaultsFrom(client, body);
}
