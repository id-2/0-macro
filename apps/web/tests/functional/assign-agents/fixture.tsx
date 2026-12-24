import '@app/index.css';
import { AnalyticsContextProvider } from '@app/lib/analytics/analytics-context';
import { PosthogProvider } from '@app/lib/analytics/posthog';
import {
  DRAFT_THREAD_ID,
  type MessageCommentOperations,
  type Root,
} from '@core/comments/commentType';
import { CommentsContext, ThreadCard } from '@core/comments/Thread';
import { initializeLexical } from '@core/component/LexicalMarkdown/init';
import { ChannelDirectoryProvider } from '@core/context/channels';
import { EmailLinksContextProvider } from '@core/context/emailLinks';
import { QuickAccessProvider } from '@core/context/quickAccess/QuickAccessProvider';
import { UserContextProvider } from '@core/context/user';
import { attachGlobalDOMScope, useHotKeyRoot } from '@core/hotkey/hotkeys';
import { EntityProvider } from '@entity';
import { staticChannelDirectory } from '@queries/channel/directory';
import { Route, Router } from '@solidjs/router';
import { QueryClient, QueryClientProvider } from '@tanstack/solid-query';
import { createSignal } from 'solid-js';
import { render } from 'solid-js/web';

const draft: Root = {
  id: DRAFT_THREAD_ID,
  rootId: DRAFT_THREAD_ID,
  threadId: DRAFT_THREAD_ID,
  anchorId: 'mark',
  owner: 'macro|me@example.com',
  author: 'macro|me@example.com',
  text: '',
  createdAt: new Date(),
  isNew: true,
  children: [],
  replyCount: 0,
};

type PostedComment = Parameters<MessageCommentOperations['createComment']>[0];

function Fixture() {
  useHotKeyRoot();
  attachGlobalDOMScope(document.body);
  const [posted, setPosted] = createSignal<PostedComment>();
  return (
    <QueryClientProvider client={new QueryClient()}>
      <AnalyticsContextProvider>
        <PosthogProvider>
          <EntityProvider>
            <UserContextProvider>
              <EmailLinksContextProvider>
                <ChannelDirectoryProvider
                  directory={staticChannelDirectory(() => [])}
                >
                  <QuickAccessProvider>
                    <main class="min-h-screen bg-panel p-6 text-ink">
                      <CommentsContext.Provider
                        value={{
                          setActiveThread: () => {},
                          setThreadHeight: () => {},
                          canComment: () => true,
                          isDocumentOwner: () => true,
                          documentId: 'document',
                          documentType: 'md',
                          highlightedCommentId: () => null,
                          // Posting stays in flight: only the request matters.
                          messageOperations: {
                            createComment: (comment) => {
                              setPosted(comment);
                              return new Promise(() => {});
                            },
                          },
                        }}
                      >
                        <ThreadCard comment={draft} isActive width={320} />
                      </CommentsContext.Provider>
                      <output hidden data-testid="posted">
                        {JSON.stringify(posted())}
                      </output>
                    </main>
                  </QuickAccessProvider>
                </ChannelDirectoryProvider>
              </EmailLinksContextProvider>
            </UserContextProvider>
          </EntityProvider>
        </PosthogProvider>
      </AnalyticsContextProvider>
    </QueryClientProvider>
  );
}

const root = document.getElementById('root');
if (!root) throw new Error('Fixture root missing');
initializeLexical();
render(
  () => (
    <Router>
      <Route path="*" component={Fixture} />
    </Router>
  ),
  root
);
