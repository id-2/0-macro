import { t } from '@app/lib/i18n';
import { useSplitLayout } from '@components/app/split-layout/layout';
import ArrowLeft from '@icon/system/regular/arrow-left.svg';
import ArrowRight from '@icon/system/regular/arrow-right.svg';
import { useQuery } from '@tanstack/solid-query';
import { createMemo, Show } from 'solid-js';
import { chapterNeighbours, readingOrder } from './book';
import { bookQueryOptions } from './book-query';
import { bookChapterContent } from './book-route';

/** Previous and next chapter links under a chapter read as part of a book. */
export function GuidePager(props: { folderId: string; documentId: string }) {
  const layout = useSplitLayout();
  const book = useQuery(() => bookQueryOptions(props.folderId));
  const neighbours = createMemo(() =>
    chapterNeighbours(readingOrder(book.data?.children ?? []), props.documentId)
  );
  const open = (chapterId: string) =>
    layout.replaceSplit({
      content: bookChapterContent(props.folderId, chapterId),
    });

  return (
    <Show when={neighbours().previous || neighbours().next}>
      <nav
        aria-label={t('markdownEditor.bookPager')}
        class="mx-auto flex max-w-3xl gap-3 px-6 pb-12"
      >
        <Show when={neighbours().previous}>
          {(chapter) => (
            <button
              type="button"
              class="flex min-w-0 flex-1 flex-col items-start gap-1 rounded-md border border-edge-muted px-4 py-3 text-left hover:bg-hover"
              onClick={() => open(chapter().id)}
            >
              <span class="flex items-center gap-1 text-xs text-ink-muted">
                <ArrowLeft class="size-3" aria-hidden="true" />
                {t('markdownEditor.bookPrevious')}
              </span>
              <span class="w-full truncate font-medium text-ink">
                {chapter().name}
              </span>
            </button>
          )}
        </Show>
        <Show when={neighbours().next}>
          {(chapter) => (
            <button
              type="button"
              class="ml-auto flex min-w-0 flex-1 flex-col items-end gap-1 rounded-md border border-edge-muted px-4 py-3 text-right hover:bg-hover"
              onClick={() => open(chapter().id)}
            >
              <span class="flex items-center gap-1 text-xs text-ink-muted">
                {t('markdownEditor.bookNext')}
                <ArrowRight class="size-3" aria-hidden="true" />
              </span>
              <span class="w-full truncate font-medium text-ink">
                {chapter().name}
              </span>
            </button>
          )}
        </Show>
      </nav>
    </Show>
  );
}
