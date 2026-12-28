import { setInterfaceLanguage } from '@app/lib/i18n';
import { formatConversationDay } from '@core/util/time';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { channelTabLabel } from '../Channel/channel-tabs';
import { formatReactorNames } from '../Message/ReactionChip';
import { getThreadReplyCountLabel } from '../Thread/utils/thread-reply-indicator-helpers';
import { callDuration, describeSystemActivity } from './system-activity';

const NOW = new Date(2026, 10, 25, 12);

beforeEach(() => setInterfaceLanguage('ru'));
afterEach(() => setInterfaceLanguage('en'));

describe('the conversation screen in Russian', () => {
  it('names tabs and days', () => {
    expect(channelTabLabel('attachments')).toBe('Вложения');
    expect(formatConversationDay(new Date(2026, 10, 25), NOW)).toBe('сегодня');
    expect(formatConversationDay(new Date(2026, 10, 24), NOW)).toBe('вчера');
    expect(formatConversationDay(new Date(2026, 10, 20), NOW)).toBe('пятница');
    expect(formatConversationDay(new Date(2026, 8, 5), NOW)).toBe('5 сент.');
  });

  it('counts replies and call time in the right plural form', () => {
    expect(getThreadReplyCountLabel(1)).toBe('ещё 1 ответ');
    expect(getThreadReplyCountLabel(3)).toBe('ещё 3 ответа');
    expect(getThreadReplyCountLabel(11, false)).toBe('11 ответов');
    expect(callDuration(3_720_000)).toBe('1 час 2 минуты');
  });

  it('describes activity and reactions without guessing a gender', () => {
    const event = {
      id: 'event',
      actorId: 'actor',
      occurredAt: NOW.toISOString(),
      action: { kind: 'participant_added' as const, participants: ['other'] },
    };
    expect(describeSystemActivity(event, 'Анна')).toBe(
      'добавляет в канал: Анна'
    );
    expect(formatReactorNames(['me', 'a:1', 'b:2'], 'me')).toBe(
      'Вы и ещё 2 человека'
    );
  });
});
