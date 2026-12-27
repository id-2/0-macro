import { useOptionalSplitRouter } from '@app/lib/split-router';
import { useUserId } from '@core/context/user';
import { fireAndForget } from '@core/util/fireAndForget';
import type { RoxFeedApi } from '@queries/rox-feed/rox-feed';
import { useNavigate } from '@solidjs/router';
import {
  type Accessor,
  createContext,
  createMemo,
  createRoot,
  type JSX,
  untrack,
  useContext,
} from 'solid-js';
import {
  createFeedSession,
  type FeedSession,
} from '../primitives/feed-session';

/** What the feed needs from the app around it. Tests provide their own. */
export type FeedContextValue = {
  userId: Accessor<string | undefined>;
  session: Accessor<FeedSession>;
  /** The server's feed; the app's own when absent. */
  api?: RoxFeedApi;
};

const FeedContext = createContext<FeedContextValue>();

export function FeedContextProvider(props: {
  value: FeedContextValue;
  children: JSX.Element;
}) {
  return (
    <FeedContext.Provider value={props.value}>
      {props.children}
    </FeedContext.Provider>
  );
}

let current: { userId: string | undefined; session: FeedSession } | undefined;

/**
 * The signed-in person's session. Home and the feed page are mounted in
 * different splits, or one after the other, so it belongs to the app and is
 * replaced only when someone else signs in.
 */
function sessionFor(userId: string | undefined): FeedSession {
  if (!current || current.userId !== userId) {
    current = {
      userId,
      session: untrack(() => createRoot(() => createFeedSession(userId))),
    };
  }
  return current.session;
}

export function useFeed(): FeedContextValue {
  const provided = useContext(FeedContext);
  if (provided) return provided;
  const userId = useUserId();
  return { userId, session: createMemo(() => sessionFor(userId())) };
}

/** Go to the feed page from another screen. */
export function useOpenFeedPage(): () => void {
  const splitRouter = useOptionalSplitRouter();
  const navigate = useNavigate();
  return () => {
    if (splitRouter) fireAndForget(splitRouter.navigate('/feed'), 'feed');
    else navigate('/app/feed');
  };
}
