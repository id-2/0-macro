import type { NotificationInboxRow } from '@app/features/notifications-inbox/context/notifications-inbox-context';
import { rowButtons } from '@app/features/notifications-inbox/primitives/row-actions';
import { setInterfaceLanguage } from '@app/lib/i18n';
import { AGENT_TURN_FAILED_REPLY } from '@core/agent-session/turn-failed-reply';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  agentRunOutcome,
  agentRunVerb,
  getNotificationContent,
} from '../notification-metadata';
import type { UnifiedNotification } from '../types';

const settled = (stopReason: string, excerpt: string | null = null) =>
  ({
    id: 'n-1',
    entity_type: 'agent_session',
    entity_id: 'session-1',
    sender_id: null,
    notification_event_type: 'agent_session_settled',
    notification_metadata: {
      tag: 'agent_session_settled',
      content: {
        stopReason,
        excerpt,
        turn: 1,
        botId: 'bot-1',
        sessionId: 'session-1',
        sessionName: 'Quarterly plan',
        botName: 'Rox',
      },
    },
  }) as UnifiedNotification;

const row = (
  notification: UnifiedNotification,
  actions: NotificationInboxRow['actions'] = []
) =>
  ({
    id: 'row',
    actions,
    content: { notifications: [notification] },
  }) as NotificationInboxRow;

beforeEach(() => setInterfaceLanguage('en'));
afterEach(() => setInterfaceLanguage('ru'));

describe('the result of an agent run', () => {
  it.each([
    ['end_turn', 'finished'],
    ['error', 'failed'],
    ['cancelled', 'cancelled'],
    ['max_tokens', 'limited'],
    ['max_turn_requests', 'limited'],
    ['refusal', 'refused'],
    ['a_reason_added_later', 'finished'],
  ])('reads %s as %s', (stopReason, outcome) => {
    expect(agentRunOutcome(settled(stopReason))).toBe(outcome);
  });

  it('names each result differently, in the interface language', () => {
    const verbs = () =>
      (['finished', 'failed', 'cancelled', 'limited', 'refused'] as const).map(
        (outcome) => agentRunVerb(outcome)
      );
    expect(new Set(verbs()).size).toBe(5);
    setInterfaceLanguage('ru');
    expect(new Set(verbs()).size).toBe(5);
    for (const verb of verbs()) expect(verb).not.toMatch(/[a-z]/i);
  });

  it('says what to do next in place of the runtime\u2019s fixed failure reply', () => {
    const data = getNotificationContent(
      settled('error', AGENT_TURN_FAILED_REPLY)
    );
    expect(JSON.stringify(data)).not.toContain(AGENT_TURN_FAILED_REPLY);
  });

  it('offers to continue only a failed run the server offers nothing for', () => {
    expect(rowButtons(row(settled('error')))).toEqual([{ kind: 'continue' }]);
    expect(rowButtons(row(settled('end_turn')))).toEqual([]);
    expect(rowButtons(row(settled('error'), [{ kind: 'open' }]))).toEqual([
      { kind: 'open' },
    ]);
  });
});
