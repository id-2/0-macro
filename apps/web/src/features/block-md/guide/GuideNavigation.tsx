import { t } from '@app/lib/i18n';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { HighlightRender } from '@core/util/searchHighlight';
import BookOpen from '@icon/system/regular/book-open.svg';
import CaretRight from '@icon/system/regular/caret-right.svg';
import { debounce } from '@solid-primitives/scheduled';
import { useQuery } from '@tanstack/solid-query';
import type { LexicalEditor } from 'lexical';
import {
  createMemo,
  createSignal,
  For,
  type JSX,
  Match,
  onCleanup,
  Show,
  Switch,
} from 'solid-js';
import {
  createVisibleHeadingKeys,
  scrollToMarkdownBlock,
  useMarkdownOutline,
} from '../component/MarkdownOutline';
import { type BookNode, filterBook, readingOrder, sectionPath } from './book';
import { bookSearchQueryOptions, useCurrentBook } from './book-query';
import { bookChapterContent } from './book-route';

type GuideNavigationProps = {
  documentId: string;
  /** The folder read as a book, or empty when the document is read alone. */
  folderId: string;
  editor: LexicalEditor | undefined;
  scrollContainer: HTMLElement | undefined;
  /** Called after the reader picks a destination, to close an overlay. */
  onNavigate?: () => void;
};

/**
 * The guide layout's left column: the chapters of the book being read, a
 * search over the whole book, and the headings of the open chapter.
 */
export function GuideNavigation(props: GuideNavigationProps) {
  return (
    <nav
      aria-label={t('markdownEditor.guideNavigation')}
      class="flex h-full min-h-0 flex-col gap-4 overflow-y-auto px-4 pb-8 pt-12 text-sm"
    >
      <Show
        when={props.folderId}
        fallback={
          <section class="flex flex-col gap-1">
            <h2 class="px-2 text-xs font-medium uppercase text-ink-muted">
              {t('markdownEditor.guideContents')}
            </h2>
            <DocumentContents {...props} />
          </section>
        }
      >
        {(folderId) => <BookNavigation {...props} folderId={folderId()} />}
      </Show>
    </nav>
  );
}

function DocumentContents(props: GuideNavigationProps) {
  const outline = useMarkdownOutline({
    editor: () => props.editor,
    enabled: () => true,
  });
  const visible = createVisibleHeadingKeys({
    editor: () => props.editor,
    scrollContainer: () => props.scrollContainer,
    headings: outline.headings,
  });
  const topLevel = createMemo(() =>
    Math.min(...outline.headings().map((heading) => heading.level))
  );

  return (
    <Show
      when={outline.headings().length > 0}
      fallback={
        <p class="px-2 text-ink-muted">{t('markdownEditor.guideNoHeadings')}</p>
      }
    >
      <ul class="flex flex-col">
        <For each={outline.headings()}>
          {(heading) => (
            <li>
              <button
                type="button"
                class="w-full truncate rounded px-2 py-1 text-left text-ink-muted hover:bg-hover hover:text-ink"
                classList={{
                  'text-ink font-medium': visible().has(heading.key),
                }}
                style={{
                  'padding-left': `${0.5 + (heading.level - topLevel()) * 0.75}rem`,
                }}
                aria-current={
                  visible().has(heading.key) ? 'location' : undefined
                }
                onClick={() => {
                  const { editor, scrollContainer } = props;
                  if (editor && scrollContainer)
                    scrollToMarkdownBlock(editor, scrollContainer, heading.key);
                  props.onNavigate?.();
                }}
              >
                {heading.text}
              </button>
            </li>
          )}
        </For>
      </ul>
    </Show>
  );
}

function BookNavigation(props: GuideNavigationProps) {
  const layout = useSplitLayout();
  const { query: bookQuery, book } = useCurrentBook(
    () => props.folderId,
    () => props.documentId
  );
  const [query, setQuery] = createSignal('');
  const [searched, setSearched] = createSignal('');
  const updateSearched = debounce((value: string) => setSearched(value), 250);
  onCleanup(() => updateSearched.clear());

  const chapterIds = createMemo(
    () => readingOrder(book()?.children ?? []).map((chapter) => chapter.id),
    [],
    {
      equals: (a, b) =>
        a.length === b.length && a.every((id, index) => id === b[index]),
    }
  );
  const contentHits = useQuery(() =>
    bookSearchQueryOptions(props.folderId, searched().trim(), chapterIds())
  );
  // Hits are cached per set of chapters; keep only chapters still readable.
  const hits = () =>
    (contentHits.data ?? []).filter((hit) =>
      chapterIds().includes(hit.chapterId)
    );
  const tree = createMemo(() => filterBook(book()?.children ?? [], query()));
  const currentPath = createMemo(
    () => new Set(sectionPath(book()?.children ?? [], props.documentId))
  );
  const inBook = () => chapterIds().includes(props.documentId);

  const openChapter = (chapterId: string) => {
    props.onNavigate?.();
    if (chapterId === props.documentId) return;
    layout.replaceSplit({
      content: bookChapterContent(props.folderId, chapterId),
    });
  };

  return (
    <Switch>
      <Match when={bookQuery.isError}>
        <p class="px-2 text-failure-ink">
          {t('markdownEditor.bookUnavailable')}
        </p>
      </Match>
      <Match when={!book()}>
        <p class="px-2 text-ink-muted" aria-busy="true">
          {t('markdownEditor.bookLoading')}
        </p>
      </Match>
      <Match when={book()}>
        {(data) => (
          <>
            <header class="flex items-center gap-2 px-2 font-semibold text-ink">
              <BookOpen class="size-4 shrink-0" aria-hidden="true" />
              <span class="truncate">{data().name}</span>
            </header>
            <input
              type="search"
              class="h-8 w-full rounded-md border border-edge-muted bg-transparent px-2 text-ink placeholder:text-ink-placeholder focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent"
              placeholder={t('markdownEditor.bookSearch')}
              aria-label={t('markdownEditor.bookSearch')}
              value={query()}
              onInput={(event) => {
                setQuery(event.currentTarget.value);
                updateSearched(event.currentTarget.value);
              }}
              onKeyDown={(event) => {
                if (event.key !== 'Escape' || !query()) return;
                event.stopPropagation();
                setQuery('');
                updateSearched.clear();
                setSearched('');
              }}
            />
            <Show when={!inBook()}>
              <p class="px-2 text-ink-muted">
                {t('markdownEditor.bookNotInBook')}
              </p>
            </Show>
            <Show when={data().truncated}>
              <p class="px-2 text-ink-muted">
                {t('markdownEditor.bookTruncated')}
              </p>
            </Show>
            <section class="flex flex-col gap-1">
              <h2 class="px-2 text-xs font-medium uppercase text-ink-muted">
                {t('markdownEditor.bookChapters')}
              </h2>
              <Show
                when={tree().length > 0}
                fallback={
                  <p class="px-2 text-ink-muted">
                    {query()
                      ? t('markdownEditor.bookNoMatches')
                      : t('markdownEditor.bookEmpty')}
                  </p>
                }
              >
                <BookTree
                  nodes={tree()}
                  depth={0}
                  forceOpen={!!query()}
                  currentPath={currentPath()}
                  documentId={props.documentId}
                  onOpen={openChapter}
                  current={<DocumentContents {...props} />}
                />
              </Show>
            </section>
            <Show when={searched().trim() && hits().length > 0}>
              <section class="flex flex-col gap-1">
                <h2 class="px-2 text-xs font-medium uppercase text-ink-muted">
                  {t('markdownEditor.bookSearchInText')}
                </h2>
                <ul class="flex flex-col gap-1">
                  <For each={hits()}>
                    {(hit) => (
                      <li>
                        <button
                          type="button"
                          class="flex w-full flex-col gap-0.5 rounded px-2 py-1 text-left hover:bg-hover"
                          onClick={() => openChapter(hit.chapterId)}
                        >
                          <span class="truncate font-medium text-ink">
                            {hit.name}
                          </span>
                          <Show when={hit.snippet}>
                            {(snippet) => (
                              <span class="line-clamp-2 text-xs text-ink-muted">
                                <HighlightRender text={snippet()} />
                              </span>
                            )}
                          </Show>
                        </button>
                      </li>
                    )}
                  </For>
                </ul>
              </section>
            </Show>
          </>
        )}
      </Match>
    </Switch>
  );
}

function BookTree(props: {
  nodes: BookNode[];
  depth: number;
  forceOpen: boolean;
  currentPath: Set<string>;
  documentId: string;
  onOpen: (chapterId: string) => void;
  /** The open chapter's own contents, shown under it in the tree. */
  current: JSX.Element;
}) {
  return (
    <ul class="flex flex-col">
      <For each={props.nodes}>
        {(node) => (
          <li>
            <Show
              when={node.kind === 'section' && node}
              fallback={
                <>
                  <button
                    type="button"
                    class="w-full truncate rounded px-2 py-1 text-left text-ink-muted hover:bg-hover hover:text-ink"
                    classList={{
                      'bg-hover text-ink font-medium':
                        node.id === props.documentId,
                    }}
                    style={{ 'padding-left': `${0.5 + props.depth * 0.75}rem` }}
                    aria-current={
                      node.id === props.documentId ? 'page' : undefined
                    }
                    onClick={() => props.onOpen(node.id)}
                  >
                    {node.name}
                  </button>
                  <Show when={node.id === props.documentId}>
                    <div
                      class="border-l border-edge-muted"
                      style={{ 'margin-left': `${1 + props.depth * 0.75}rem` }}
                    >
                      {props.current}
                    </div>
                  </Show>
                </>
              }
            >
              {(section) => (
                <BookSection
                  section={section()}
                  depth={props.depth}
                  forceOpen={props.forceOpen}
                  currentPath={props.currentPath}
                  documentId={props.documentId}
                  onOpen={props.onOpen}
                  current={props.current}
                />
              )}
            </Show>
          </li>
        )}
      </For>
    </ul>
  );
}

function BookSection(props: {
  section: Extract<BookNode, { kind: 'section' }>;
  depth: number;
  forceOpen: boolean;
  currentPath: Set<string>;
  documentId: string;
  onOpen: (chapterId: string) => void;
  current: JSX.Element;
}) {
  const [toggled, setToggled] = createSignal<boolean>();
  const open = () =>
    props.forceOpen || (toggled() ?? props.currentPath.has(props.section.id));

  return (
    <>
      <button
        type="button"
        class="flex w-full items-center gap-1 rounded px-2 py-1 text-left font-medium text-ink hover:bg-hover"
        style={{ 'padding-left': `${0.25 + props.depth * 0.75}rem` }}
        aria-expanded={open()}
        onClick={() => setToggled(!open())}
      >
        <CaretRight
          class="size-3 shrink-0 transition-transform"
          classList={{ 'rotate-90': open() }}
          aria-hidden="true"
        />
        <span class="truncate">{props.section.name}</span>
      </button>
      <Show when={open()}>
        <BookTree
          nodes={props.section.children}
          depth={props.depth + 1}
          forceOpen={props.forceOpen}
          currentPath={props.currentPath}
          documentId={props.documentId}
          onOpen={props.onOpen}
          current={props.current}
        />
      </Show>
    </>
  );
}
