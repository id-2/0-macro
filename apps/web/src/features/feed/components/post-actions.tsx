import { t } from '@app/lib/i18n';
import CommentIcon from '@icon/system/regular/chat-circle.svg';
import MinusIcon from '@icon/system/regular/minus.svg';
import PlusIcon from '@icon/system/regular/plus.svg';
import SaveIcon from '@icon/system/regular/star.svg';
import type { FeedPost } from '@queries/rox-feed/rox-feed';
import { Button } from '@ui';
import { For, type JSX, Show } from 'solid-js';
import { compactCount } from '../core/format';
import { ViewCount } from './view-count';

/** The reactions the server accepts, in the order they are offered. */
const REACTIONS = ['❤️', '🔥', '💡', '👍', '🎯', '🚀'] as const;

function VoteButton(props: {
  direction: 1 | -1;
  post: FeedPost;
  onVote: (direction: -1 | 0 | 1) => void;
  icon: JSX.Element;
}) {
  const isPlus = () => props.direction === 1;
  const count = () => (isPlus() ? props.post.upvotes : props.post.downvotes);
  const pressed = () => props.post.viewerVote === props.direction;
  return (
    <Button
      variant="ghost"
      size="xs"
      aria-pressed={pressed()}
      aria-label={t(isPlus() ? 'feed.votePlus' : 'feed.voteMinus', {
        count: count(),
      })}
      tooltip={t(isPlus() ? 'feed.votePlusHint' : 'feed.voteMinusHint')}
      onClick={() => props.onVote(pressed() ? 0 : props.direction)}
    >
      {props.icon}
      <span class="tabular-nums">{compactCount(count())}</span>
    </Button>
  );
}

/** What a reader can do with a post, and how others received it. */
export function PostActions(props: {
  post: FeedPost;
  /** Offer every reaction, not only those already given. */
  expanded: boolean;
  onVote: (direction: -1 | 0 | 1) => void;
  onReact: (emoji: string) => void;
  onSave: () => void;
  onOpenComments: () => void;
}) {
  const given = (emoji: string) =>
    props.post.reactions.find((reaction) => reaction.emoji === emoji);
  const offered = () =>
    REACTIONS.filter((emoji) => props.expanded || given(emoji));

  return (
    <div class="-ml-1.5 flex flex-wrap items-center gap-x-1 gap-y-0.5">
      <div role="group" aria-label={t('feed.votes')} class="flex items-center">
        <VoteButton
          direction={1}
          post={props.post}
          onVote={props.onVote}
          icon={<PlusIcon class="size-3" aria-hidden="true" />}
        />
        <VoteButton
          direction={-1}
          post={props.post}
          onVote={props.onVote}
          icon={<MinusIcon class="size-3" aria-hidden="true" />}
        />
      </div>
      <Show when={offered().length > 0}>
        <div
          role="group"
          aria-label={t('feed.reactions')}
          class="flex flex-wrap items-center"
        >
          <For each={offered()}>
            {(emoji) => (
              <Button
                variant="ghost"
                size="xs"
                aria-pressed={given(emoji)?.mine ?? false}
                aria-label={t('feed.reaction', {
                  emoji,
                  count: given(emoji)?.count ?? 0,
                })}
                onClick={() => props.onReact(emoji)}
              >
                <span aria-hidden="true">{emoji}</span>
                <Show when={given(emoji)}>
                  {(reaction) => (
                    <span class="tabular-nums">
                      {compactCount(reaction().count)}
                    </span>
                  )}
                </Show>
              </Button>
            )}
          </For>
        </div>
      </Show>
      <Button
        variant="ghost"
        size="xs"
        aria-label={t('feed.commentsCount', {
          count: props.post.commentsCount,
        })}
        onClick={() => props.onOpenComments()}
      >
        <CommentIcon class="size-3" aria-hidden="true" />
        <span class="tabular-nums">
          {compactCount(props.post.commentsCount)}
        </span>
      </Button>
      <span class="ml-auto flex items-center gap-1">
        <ViewCount count={props.post.viewsCount} />
        <Button
          variant="ghost"
          size="icon-xs"
          aria-pressed={props.post.viewerBookmarked}
          aria-label={t(
            props.post.viewerBookmarked ? 'feed.unsavePost' : 'feed.savePost'
          )}
          tooltip={t(
            props.post.viewerBookmarked ? 'feed.unsavePost' : 'feed.savePost'
          )}
          onClick={() => props.onSave()}
        >
          <SaveIcon class="size-3.5" aria-hidden="true" />
        </Button>
      </span>
    </div>
  );
}
