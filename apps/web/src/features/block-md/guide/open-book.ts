import { t } from '@app/lib/i18n';
import type { SplitContent } from '@components/app/split-layout/layoutManager';
import { toast } from '@core/component/Toast/Toast';
import { queryClient } from '@queries/client';
import { setMarkdownGuideMode } from '../guide-mode';
import { readingOrder } from './book';
import { bookQueryOptions } from './book-query';
import { bookChapterContent } from './book-route';

/**
 * Opens a folder as a book: turns on the guide layout and opens the first
 * chapter the reader can open, with the folder's chapters beside it.
 */
export async function openFolderAsBook(
  folderId: string,
  open: (content: SplitContent) => void
): Promise<void> {
  let book;
  try {
    book = await queryClient.fetchQuery(bookQueryOptions(folderId, ''));
  } catch {
    toast.failure(t('markdownEditor.bookUnavailable'));
    return;
  }
  const first = readingOrder(book.children)[0];
  if (!first) {
    toast.alert(
      book.truncated
        ? t('markdownEditor.bookTruncated')
        : t('markdownEditor.bookEmpty')
    );
    return;
  }
  setMarkdownGuideMode(true);
  open(bookChapterContent(folderId, first.id));
}
