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
  type BlockViewConfig,
  type BlockViewRow,
  readsWorkspace,
} from './block-views';

/** The rows a view shows: the open document's blocks, or a workspace query's. */
export function createViewRows(source: {
  editor: LexicalEditor;
  outline: Accessor<readonly OutlineBlock[]>;
  config: Accessor<BlockViewConfig | undefined>;
}) {
  const across = () => readsWorkspace(source.config());
  const showing = createMemo(() => !!source.config());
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
  const rows = createMemo((): BlockViewRow[] => {
    const current = source.outline();
    if (!showing()) return [];
    if (across())
      return remote.isSuccess ? blockQueryRows(remote.data.items) : [];
    return source.editor.getEditorState().read(() => current.map($projectRow));
  });
  return {
    rows,
    /** Whether the view reads other documents, whose blocks it cannot edit. */
    across,
    failed: () => across() && remote.isError,
    truncated: () =>
      across() &&
      remote.isSuccess &&
      remote.data.items.length >= WORKSPACE_ROW_LIMIT,
  };
}
