import '@app/index.css';
import { CollapseLongContentProvider } from '@channel/Message/context';
import { initializeLexical } from '@core/component/LexicalMarkdown/init';
import { ToastRegion } from '@core/component/Toast/ToastRegion';
import { UserContextProvider } from '@core/context/user';
import { queryClient } from '@queries/client';
import type { MessageListItem } from '@service-storage/messages';
import { QueryClientProvider } from '@tanstack/solid-query';
import { For } from 'solid-js';
import { render } from 'solid-js/web';

// Match app startup order so the message editor's circular imports initialize.
initializeLexical();
const { ChannelMessage } = await import('@channel/Message/ChannelMessage');
const { SuggestedEditsProvider } = await import(
  '@core/messages/SuggestedEdits'
);

const AT = '2026-01-02T12:00:00Z';
const PARENT = { type: 'document', id: 'doc' } as const;

const message = (id: string, name: string, content: string) => ({
  id,
  parent: PARENT,
  thread_id: id === 'root' ? null : 'root',
  content,
  // Only a bot's reply can carry a suggestion; the name needs no profile lookup.
  sender_id: id === 'root' ? '' : `bot|${id}`,
  imported_author: { name },
  created_at: AT,
  updated_at: AT,
  attachments: [],
  mentions: [],
  reactions: [],
  kind: 'message' as const,
});

const replies = [
  message('first', 'Agent one', 'The date moved.'),
  message('second', 'Agent two', 'Shorter.'),
];
const query = new URLSearchParams(location.search);
const on = query.get('on') ?? 'text';

const root: MessageListItem = {
  ...message('root', 'Morgan Ellison', 'Can this be clearer?'),
  state: {
    root_id: 'root',
    user_id: '',
    resolved: false,
    anchor: on === 'text' ? { type: 'markdown', mark_id: 'mark' } : null,
    detached_text: on === 'deleted-text' ? '' : null,
    created_at: AT,
    updated_at: AT,
  },
  thread: { reply_count: 2, preview: replies, latest_reply_at: AT },
};

const canDecide = !query.has('view-only');

// 280px is the narrowest margin card.
render(
  () => (
    <QueryClientProvider client={queryClient}>
      <UserContextProvider>
        <ToastRegion />
        <main class="w-[280px] bg-page p-2 text-ink">
          <CollapseLongContentProvider value={true}>
            <SuggestedEditsProvider root={root} canDecide={canDecide}>
              <For each={[root, ...replies]}>
                {(item) => <ChannelMessage message={item} />}
              </For>
            </SuggestedEditsProvider>
          </CollapseLongContentProvider>
        </main>
      </UserContextProvider>
    </QueryClientProvider>
  ),
  document.getElementById('root')!
);
