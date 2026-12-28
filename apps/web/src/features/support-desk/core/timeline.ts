import type { MessageData } from '@core/messages/types';
import type { MessageListItem } from '@service-storage/messages';

const GROUP_WINDOW_MS = 5 * 60_000;

/** A root message with the replies the timeline carries. */
export type SupportThreadRow = {
  root: MessageListItem;
  replies: MessageData[];
  /** Replies the server has beyond `replies`. */
  hiddenReplies: number;
  /** Written by the same person shortly after the row above. */
  grouped: boolean;
};

const byCreation = (
  a: Pick<MessageData, 'created_at' | 'id'>,
  b: Pick<MessageData, 'created_at' | 'id'>
) =>
  Date.parse(a.created_at) - Date.parse(b.created_at) ||
  a.id.localeCompare(b.id);

/** The loaded pages as one conversation, oldest first, each message once. */
export function buildSupportRows(
  pages: readonly { items: readonly MessageListItem[] }[]
): SupportThreadRow[] {
  const roots = new Map<string, MessageListItem>();
  for (const page of pages)
    for (const item of page.items)
      if (!roots.has(item.id)) roots.set(item.id, item);

  const rows: SupportThreadRow[] = [];
  for (const root of [...roots.values()].sort(byCreation)) {
    // A deleted root stays only while it holds an answered thread together.
    if (root.deleted_at && root.thread.reply_count === 0) continue;
    const previous = rows.at(-1);
    rows.push({
      root,
      replies: [...root.thread.preview].sort(byCreation),
      hiddenReplies: Math.max(
        0,
        root.thread.reply_count - root.thread.preview.length
      ),
      grouped:
        previous !== undefined &&
        previous.replies.length === 0 &&
        !previous.root.deleted_at &&
        !root.deleted_at &&
        previous.root.sender_id === root.sender_id &&
        Date.parse(root.created_at) - Date.parse(previous.root.created_at) <
          GROUP_WINDOW_MS,
    });
  }
  return rows;
}

/** Ids of everything the server has confirmed, replies included. */
export function deliveredIds(rows: readonly SupportThreadRow[]): Set<string> {
  return new Set(
    rows.flatMap((row) => [row.root.id, ...row.replies.map(({ id }) => id)])
  );
}

/** One line of plain text for a list row. */
export function previewText(content: string): string {
  return content
    .replace(/<m-[a-z-]+>([\s\S]*?)<\/m-[a-z-]+>/g, (_, body: string) => {
      const name =
        /"(?:displayName|documentName|name|email)"\s*:\s*"([^"]+)"/.exec(body);
      return name ? `@${name[1]}` : '';
    })
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/[*_`~#>]+/g, '')
    .replace(/\s+/g, ' ')
    .trim();
}
