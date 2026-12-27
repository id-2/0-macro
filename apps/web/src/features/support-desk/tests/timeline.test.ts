import type { MessageListItem } from '@service-storage/messages';
import { describe, expect, it } from 'vitest';
import { buildSupportRows, deliveredIds, previewText } from '../core/timeline';

function message(
  id: string,
  sender: string,
  minute: number,
  extra: Partial<MessageListItem> = {}
): MessageListItem {
  const at = new Date(Date.UTC(2026, 0, 1, 10, minute)).toISOString();
  return {
    id,
    parent: { type: 'channel', id: 'channel-1' },
    sender_id: sender,
    content: id,
    created_at: at,
    updated_at: at,
    attachments: [],
    mentions: [],
    reactions: [],
    state: {
      root_id: id,
      user_id: sender,
      resolved: false,
      created_at: at,
      updated_at: at,
    },
    thread: { preview: [], reply_count: 0 },
    ...extra,
  };
}

describe('buildSupportRows', () => {
  it('orders newest-first pages oldest first and keeps each message once', () => {
    const rows = buildSupportRows([
      { items: [message('c', 'anna', 9), message('b', 'support', 5)] },
      { items: [message('b', 'support', 5), message('a', 'anna', 1)] },
    ]);
    expect(rows.map(({ root }) => root.id)).toEqual(['a', 'b', 'c']);
  });

  it('groups one author’s messages unless a thread or time parts them', () => {
    const threaded = {
      preview: [message('b1', 'support', 3)],
      reply_count: 4,
    };
    const rows = buildSupportRows([
      {
        items: [
          message('a', 'anna', 1),
          message('b', 'anna', 2, { thread: threaded }),
          message('c', 'anna', 4),
          message('d', 'anna', 20),
        ],
      },
    ]);
    expect(rows.map(({ grouped }) => grouped)).toEqual([
      false,
      true,
      false,
      false,
    ]);
    expect(rows[1]?.hiddenReplies).toBe(3);
    expect([...deliveredIds(rows)]).toEqual(['a', 'b', 'b1', 'c', 'd']);
  });

  it('drops a deleted message unless replies hang from it', () => {
    const deleted_at = '2026-01-01T11:00:00Z';
    const rows = buildSupportRows([
      {
        items: [
          message('gone', 'anna', 1, { deleted_at }),
          message('kept', 'anna', 2, {
            deleted_at,
            thread: { preview: [message('r', 'boris', 3)], reply_count: 1 },
          }),
        ],
      },
    ]);
    expect(rows.map(({ root }) => root.id)).toEqual(['kept']);
  });
});

describe('previewText', () => {
  it('shows text without markup and names mentions', () => {
    expect(
      previewText(
        '**Hi** <m-user-mention>{"userId":"1","displayName":"Anna"}</m-user-mention>, see [the page](https://example.com)\n\nnow'
      )
    ).toBe('Hi @Anna, see the page now');
  });
});
