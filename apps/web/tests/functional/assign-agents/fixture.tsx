import '@app/index.css';
import { AnalyticsContextProvider } from '@app/lib/analytics/analytics-context';
import { PosthogProvider } from '@app/lib/analytics/posthog';
import { MobileDrawer } from '@components/app/mobile/MobileDrawer';
import {
  DRAFT_THREAD_ID,
  type MessageCommentOperations,
  type Root,
} from '@core/comments/commentType';
import { CommentsContext, ThreadBody, ThreadCard } from '@core/comments/Thread';
import { initializeLexical } from '@core/component/LexicalMarkdown/init';
import { ChannelDirectoryProvider } from '@core/context/channels';
import { EmailLinksContextProvider } from '@core/context/emailLinks';
import { QuickAccessProvider } from '@core/context/quickAccess/QuickAccessProvider';
import { UserContextProvider } from '@core/context/user';
import { attachGlobalDOMScope, useHotKeyRoot } from '@core/hotkey/hotkeys';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { EntityProvider } from '@entity';
import { staticChannelDirectory } from '@queries/channel/directory';
import { Route, Router } from '@solidjs/router';
import { QueryClient, QueryClientProvider } from '@tanstack/solid-query';
import { createSignal, Show } from 'solid-js';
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

/** The document's comment sheet: closing it discards the draft. */
function DraftSheet() {
  const [open, setOpen] = createSignal(true);
  return (
    <MobileDrawer
      side="bottom"
      open={open()}
      onOpenChange={setOpen}
      closeOnOutsidePointerStrategy="pointerdown"
      preventScroll={false}
      preventScrollbarShift={false}
    >
      <MobileDrawer.Portal>
        <MobileDrawer.Overlay />
        <MobileDrawer.Content aria-label="Comments">
          <MobileDrawer.Handle class="pb-1" />
          <MobileDrawer.ScrollBody class="px-3">
            <ThreadBody comment={draft} isActive hideReplyInput />
          </MobileDrawer.ScrollBody>
        </MobileDrawer.Content>
      </MobileDrawer.Portal>
    </MobileDrawer>
  );
}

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
                        <Show
                          when={isTouchDevice()}
                          fallback={
                            <ThreadCard comment={draft} isActive width={320} />
                          }
                        >
                          <DraftSheet />
                        </Show>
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
