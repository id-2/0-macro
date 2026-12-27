import type { FeedCategory, FeedPost } from '@queries/rox-feed/rox-feed';
import { Tooltip } from '@ui';
import { Show } from 'solid-js';
import { feedCategoryLabel } from '../core/categories';
import { fullDate, shortDate, sourceRoleLabel } from '../core/format';

/** Who a post is from, what they are to the reader, its topic and its date. */
export function PostByline(props: {
  post: FeedPost;
  categories: readonly FeedCategory[];
}) {
  const role = () => sourceRoleLabel(props.post);
  return (
    <p class="flex min-w-0 flex-wrap items-center gap-x-1.5 text-[11px] text-ink-muted">
      <span class="max-w-full truncate">{props.post.sourceName}</span>
      <Show
        when={props.post.sourceDescription}
        fallback={<span class="text-ink-extra-muted">{role()}</span>}
      >
        {(description) => (
          <Tooltip label={description()}>
            <span class="text-ink-extra-muted" tabIndex={0}>
              {role()}
            </span>
          </Tooltip>
        )}
      </Show>
      <span aria-hidden="true">·</span>
      <span>
        {feedCategoryLabel(props.post.categorySlug, props.categories)}
      </span>
      <span aria-hidden="true">·</span>
      <Tooltip label={fullDate(props.post.publishedAt)}>
        <time datetime={props.post.publishedAt}>
          {shortDate(props.post.publishedAt)}
        </time>
      </Tooltip>
    </p>
  );
}
