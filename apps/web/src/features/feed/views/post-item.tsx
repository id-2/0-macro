import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import { getAllowedHttpUrl, openExternalUrl } from '@core/util/url';
import {
  type FeedCategory,
  type FeedPost,
  recordFeedView,
  useFeedPostAction,
} from '@queries/rox-feed/rox-feed';
import { Button, cn } from '@ui';
import { createEffect, createUniqueId, on, Show } from 'solid-js';
import { PostActions } from '../components/post-actions';
import { PostByline } from '../components/post-byline';
import { useFeed } from '../context/feed-context';
import { PostComments } from './post-comments';

/**
 * One post in the list. Its title opens it in place, with the whole text,
 * every reaction and the comments, so the list around it stays put.
 */
export function PostItem(props: {
  post: FeedPost;
  categories: readonly FeedCategory[];
}) {
  const feed = useFeed();
  const action = useFeedPostAction(feed.api);
  const contentId = createUniqueId();
  let article: HTMLElement | undefined;

  const isOpen = () => feed.session().place.openPostId === props.post.id;
  const isCard = () => feed.session().settings.viewMode === 'cards';
  const image = () => getAllowedHttpUrl(props.post.mediaUrl);
  const link = () => getAllowedHttpUrl(props.post.url);

  const countView = async () => {
    const session = feed.session();
    const postId = props.post.id;
    if (!session.markViewed(postId)) return;
    try {
      await recordFeedView(postId, feed.api);
    } catch (error) {
      session.forgetViewed(postId);
      throw error;
    }
  };
  const act = (input: Parameters<typeof action.mutate>[0]) =>
    action.mutate(input, {
      onError: () => toast.failure(t('feed.actionFailed')),
    });

  // Opened here or from another surface, it counts as read once.
  createEffect(
    on(isOpen, (open) => {
      if (open) fireAndForget(countView(), 'feed.view');
    })
  );
  createEffect(
    on(
      () => feed.session().place.revealPostId === props.post.id,
      (asked) => {
        if (!asked) return;
        article?.scrollIntoView?.({ block: 'nearest' });
        feed.session().revealed();
      }
    )
  );

  return (
    <article
      ref={article}
      aria-labelledby={`${contentId}-title`}
      class={cn(
        'min-w-0',
        isCard()
          ? 'rounded-xl border border-edge-muted/70 bg-surface p-3'
          : 'py-2.5'
      )}
    >
      <h2 id={`${contentId}-title`} class="text-[13px] font-normal text-ink">
        <button
          type="button"
          class="w-full rounded-sm text-left outline-none hover:text-ink-muted keyboard:focus-visible:ring-2 keyboard:focus-visible:ring-accent"
          aria-expanded={isOpen()}
          aria-controls={contentId}
          onClick={() => feed.session().togglePost(props.post.id)}
        >
          <span class={cn(!isOpen() && 'line-clamp-2')}>
            {props.post.title}
          </span>
        </button>
      </h2>
      <PostByline post={props.post} categories={props.categories} />
      <div id={contentId}>
        <Show when={isOpen() || isCard()}>
          <Show when={props.post.summary}>
            <p
              class={cn(
                'mt-1.5 whitespace-pre-wrap break-words text-[13px] text-ink-muted',
                !isOpen() && 'line-clamp-3'
              )}
            >
              {props.post.summary}
            </p>
          </Show>
          <Show when={image()}>
            {(url) => (
              <img
                src={url()}
                alt=""
                loading="lazy"
                referrerpolicy="no-referrer"
                class="mt-2 max-h-72 w-full rounded-lg object-cover"
              />
            )}
          </Show>
        </Show>
        <Show when={isOpen() && link()}>
          {(url) => (
            <Button
              variant="link"
              size="sm"
              class="mt-1 px-0"
              onClick={() => openExternalUrl(url())}
            >
              {t('feed.readAt', { host: new URL(url()).hostname })}
            </Button>
          )}
        </Show>
      </div>
      <PostActions
        post={props.post}
        expanded={isOpen()}
        onVote={(direction) =>
          act({ kind: 'vote', itemId: props.post.id, direction })
        }
        onReact={(emoji) =>
          act({ kind: 'reaction', itemId: props.post.id, emoji })
        }
        onSave={() => act({ kind: 'bookmark', itemId: props.post.id })}
        onOpenComments={() => feed.session().togglePost(props.post.id)}
      />
      <Show when={isOpen()}>
        <PostComments postId={props.post.id} />
      </Show>
    </article>
  );
}
