import { throwOnErr } from '@core/util/result';
import { searchClient } from '@service-search/client';
import { useQuery } from '@tanstack/solid-query';
import type { LexicalEditor } from 'lexical';
import { type Accessor, createMemo } from 'solid-js';
import { $projectRow } from './block-data';
import type { OutlineBlock } from './block-outline';
import {
  blockQueryRequest,
  blockQueryRows,
  WORKSPACE_ROW_LIMIT,
} from './block-query';
import {
  createBlockNames,
  fetchAllRelated,
  RELATED_REFRESH_MS,
} from './block-related';
import {
  deriveRows,
  indexRelated,
  relationTargets,
  rollupSources,
} from './block-rollups';
import {
  type BlockViewConfig,
  type BlockViewRow,
  readsWorkspace,
} from './block-views';

const sameJson = (a: unknown, b: unknown) =>
  JSON.stringify(a) === JSON.stringify(b);

/** The rows a view shows: the open document's blocks, or a workspace query's,
 * with their relations named and their rollups calculated. */
export function createViewRows(source: {
  editor: LexicalEditor;
  documentId: string;
  outline: Accessor<readonly OutlineBlock[]>;
  config: Accessor<BlockViewConfig | undefined>;
}) {
  const across = () => readsWorkspace(source.config());
  const showing = createMemo(() => !!source.config());
  const local = createMemo((): BlockViewRow[] => {
    const current = source.outline();
    return showing()
      ? source.editor.getEditorState().read(() => current.map($projectRow))
      : [];
  });
  const request = createMemo(() => {
    const current = source.config();
    return current && readsWorkspace(current)
      ? blockQueryRequest(current)
      : undefined;
  });
  const remote = useQuery(() => ({
    queryKey: ['block-md', 'block-query', request()],
    queryFn: async () =>
      await throwOnErr(
        async () => await searchClient.searchBlocks(request() ?? {})
      ),
    enabled: !!request(),
    // Access can be revoked at any time; the service checks it on each read.
    staleTime: 0,
    refetchOnWindowFocus: true,
  }));
  const stored = createMemo((): BlockViewRow[] => {
    if (!across()) return local();
    return remote.isSuccess ? blockQueryRows(remote.data.items) : [];
  });

  const wanted = createMemo(() => rollupSources(stored()), [], {
    equals: sameJson,
  });
  // The service returns only blocks this reader can open, so a rollup never
  // includes a value they could not read. Read again while the view is open:
  // the blocks, and the reader's access to them, change in other documents.
  const related = useQuery(() => ({
    queryKey: ['block-md', 'related-blocks', wanted()],
    queryFn: async ({ signal }) => await fetchAllRelated(wanted(), signal),
    enabled: wanted().length > 0,
    staleTime: 0,
    // Neither a failing service nor too many blocks get better by asking on.
    refetchInterval: ({ state }) =>
      state.status === 'success' && state.data ? RELATED_REFRESH_MS : false,
    refetchOnWindowFocus: true,
  }));
  // The open document's own blocks are read from the editor, so an edit shows
  // at once rather than when the search service has indexed it.
  const relatedTo = createMemo(() =>
    wanted().length > 0 && related.isSuccess && related.data
      ? indexRelated([
          ...local(),
          ...related.data.filter(
            (row) => row.source?.documentId !== source.documentId
          ),
        ])
      : undefined
  );
  const name = createBlockNames({
    documentId: source.documentId,
    outline: source.outline,
    ids: () => relationTargets(stored()),
  });
  const rows = createMemo(() =>
    deriveRows(stored(), { name, related: relatedTo() })
  );
  return {
    rows,
    /** Whether the view reads other documents, whose blocks it cannot edit. */
    across,
    failed: () => across() && remote.isError,
    rollupsFailed: () =>
      wanted().length > 0 &&
      (related.isError || (related.isSuccess && !related.data)),
    truncated: () =>
      across() &&
      remote.isSuccess &&
      remote.data.items.length >= WORKSPACE_ROW_LIMIT,
  };
}
