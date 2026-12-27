import type { FeedPost } from '@service-storage/graphql-rox-feed';
import { match } from 'ts-pattern';

/** What a person does with one post. */
export type FeedPostAction =
  | { kind: 'vote'; itemId: string; direction: -1 | 0 | 1 }
  | { kind: 'reaction'; itemId: string; emoji: string }
  | { kind: 'bookmark'; itemId: string };

function voted(post: FeedPost, direction: -1 | 0 | 1): FeedPost {
  const count = (value: -1 | 1) =>
    Number(direction === value) - Number(post.viewerVote === value);
  return {
    ...post,
    viewerVote: direction,
    upvotes: post.upvotes + count(1),
    downvotes: post.downvotes + count(-1),
  };
}

function reacted(post: FeedPost, emoji: string): FeedPost {
  const current = post.reactions.find((reaction) => reaction.emoji === emoji);
  if (!current) {
    return {
      ...post,
      reactions: [...post.reactions, { emoji, count: 1, mine: true }],
    };
  }
  const next = {
    ...current,
    mine: !current.mine,
    count: current.count + (current.mine ? -1 : 1),
  };
  return {
    ...post,
    reactions: post.reactions
      .map((reaction) => (reaction === current ? next : reaction))
      .filter((reaction) => reaction.count > 0),
  };
}

/** The post as it looks once `action` is accepted. */
export function applyFeedPostAction(
  post: FeedPost,
  action: FeedPostAction
): FeedPost {
  return match(action)
    .with({ kind: 'vote' }, ({ direction }) => voted(post, direction))
    .with({ kind: 'reaction' }, ({ emoji }) => reacted(post, emoji))
    .with({ kind: 'bookmark' }, () => ({
      ...post,
      viewerBookmarked: !post.viewerBookmarked,
    }))
    .exhaustive(() => post);
}

/** The action that takes `action` back from `post`, as it was before it. */
export function undoFeedPostAction(
  before: FeedPost,
  action: FeedPostAction
): FeedPostAction {
  if (action.kind !== 'vote') return action;
  const direction =
    before.viewerVote === 1 ? 1 : before.viewerVote === -1 ? -1 : 0;
  return { ...action, direction };
}
