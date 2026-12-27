import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import {
  type FeedComment,
  useAddFeedComment,
  useFeedComments,
} from '@queries/rox-feed/rox-feed';
import { Button, RadioGroup, TextField } from '@ui';
import { For, Show } from 'solid-js';
import { FeedNotice } from '../components/feed-notice';
import { FeedSkeleton } from '../components/feed-skeleton';
import { useFeed } from '../context/feed-context';
import { shortDate } from '../core/format';
import type { CommentVisibility } from '../primitives/feed-session';

const VISIBILITIES: readonly CommentVisibility[] = [
  'public',
  'private_named',
  'private_anon',
];

function CommentRow(props: { comment: FeedComment }) {
  const author = () =>
    props.comment.isOwnComment
      ? t('feed.commentOwn')
      : (props.comment.authorName ?? t('feed.commentAnonymous'));
  return (
    <li class="py-2">
      <p class="flex flex-wrap items-center gap-x-1.5 text-[11px] text-ink-muted">
        <span class="text-ink">{author()}</span>
        <time datetime={props.comment.createdAt}>
          {shortDate(props.comment.createdAt)}
        </time>
        <Show when={props.comment.visibility !== 'public'}>
          <span class="text-ink-extra-muted">
            {t(
              props.comment.visibility === 'private_anon'
                ? 'feed.commentMarkAnonymous'
                : 'feed.commentMarkPrivate'
            )}
          </span>
        </Show>
      </p>
      <p class="mt-0.5 whitespace-pre-wrap break-words text-[13px] text-ink">
        {props.comment.body}
      </p>
    </li>
  );
}

function CommentComposer(props: { postId: string }) {
  const feed = useFeed();
  const add = useAddFeedComment(feed.userId, feed.api);
  const draft = () => feed.session().commentDraft(props.postId);

  const send = async () => {
    const session = feed.session();
    const itemId = props.postId;
    const { body, visibility } = draft();
    if (!body.trim() || add.isPending) return;
    // The server signs the comment with the person's own profile name.
    await add.mutateAsync({ itemId, authorName: '', body, visibility });
    // Whatever was typed while it was being sent is the next comment.
    if (session.commentDraft(itemId).body === body) {
      session.setCommentDraft(itemId, { body: '' });
    }
  };
  const submit = () => fireAndForget(send(), 'feed.comment');

  return (
    <form
      class="flex flex-col gap-2 pt-2"
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
    >
      <TextField
        value={draft().body}
        onChange={(body) =>
          feed.session().setCommentDraft(props.postId, { body })
        }
      >
        <TextField.TextArea
          aria-label={t('feed.commentPlaceholder')}
          autoResize
          rows={2}
          maxLength={5000}
          class="text-[13px]"
          placeholder={t('feed.commentPlaceholder')}
          onKeyDown={(event: KeyboardEvent) => {
            if (event.key !== 'Enter' || !(event.metaKey || event.ctrlKey)) {
              return;
            }
            event.preventDefault();
            submit();
          }}
        />
      </TextField>
      <RadioGroup
        class="flex flex-wrap gap-x-4 gap-y-1 text-xs text-ink-muted"
        aria-label={t('feed.commentVisibility')}
        value={draft().visibility}
        onChange={(value) =>
          feed.session().setCommentDraft(props.postId, {
            visibility: value as CommentVisibility,
          })
        }
      >
        <For each={VISIBILITIES}>
          {(visibility) => (
            <RadioGroup.Item value={visibility} class="gap-1.5">
              <RadioGroup.ItemControl />
              <RadioGroup.ItemLabel>
                {t(`feed.visibility_${visibility}`)}
              </RadioGroup.ItemLabel>
            </RadioGroup.Item>
          )}
        </For>
      </RadioGroup>
      <div class="flex flex-wrap items-center justify-between gap-2">
        <p
          class="text-[11px] text-ink-extra-muted"
          classList={{ 'text-failure': add.isError }}
          role={add.isError ? 'alert' : undefined}
        >
          {add.isError
            ? t('feed.commentFailed')
            : t(`feed.visibilityHint_${draft().visibility}`)}
        </p>
        <Button
          type="submit"
          variant="secondary"
          size="sm"
          loading={add.isPending}
          disabled={!draft().body.trim()}
        >
          {t('feed.commentSend')}
        </Button>
      </div>
    </form>
  );
}

/** Comments the reader may see under an opened post, and a place to add one. */
export function PostComments(props: { postId: string }) {
  const feed = useFeed();
  const query = useFeedComments(feed.userId, () => props.postId, feed.api);
  const comments = () => (query.isPending ? undefined : query.data);

  return (
    <section
      aria-label={t('feed.comments')}
      class="mt-3 border-t border-edge-muted/70 pt-2"
    >
      <Show
        when={comments()}
        fallback={
          <Show when={query.isError} fallback={<FeedSkeleton rows={1} />}>
            <FeedNotice
              compact
              title={t('feed.commentsFailed')}
              onRetry={() => fireAndForget(query.refetch(), 'feed.comments')}
            />
          </Show>
        }
      >
        {(list) => (
          <Show
            when={list().length > 0}
            fallback={
              <p class="py-1 text-xs text-ink-muted">
                {t('feed.commentsNone')}
              </p>
            }
          >
            <ul class="divide-y divide-edge-muted/45">
              <For each={list()}>
                {(comment) => <CommentRow comment={comment} />}
              </For>
            </ul>
          </Show>
        )}
      </Show>
      <CommentComposer postId={props.postId} />
    </section>
  );
}
