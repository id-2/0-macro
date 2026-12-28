import {
  loadMarkdownDocument,
  type MarkdownDocumentData,
} from '@app/features/block-md/queries/markdown-document';
import type { CollabMarkdownSession } from '@core/collab-surface/types';
import { fireAndForget } from '@core/util/fireAndForget';
import { queryClient } from '@queries/client';
import { documentLoadKeys } from '@queries/storage/documentLoad/keys';
import { createLoroManager } from '@rox-one/collaboration/collab/manager';
import { MARKDOWN_LORO_SCHEMA } from '@rox-one/lexical-core/markdown-loro-schema';
import { storageServiceClient } from '@service-storage/client';
import {
  createMemo,
  createResource,
  createSignal,
  type JSX,
  Match,
  onCleanup,
  Show,
  Switch,
} from 'solid-js';

/** How often a mounted embed rechecks that its viewer can still read it. */
export const ACCESS_RECHECK_MS = 30_000;
/**
 * Errors meaning this viewer can no longer open the source document. An
 * UNAUTHORIZED session refresh failure can also appear offline, so it is not
 * one.
 */
export const ACCESS_DENIED: readonly string[] = ['FORBIDDEN', 'NOT_FOUND'];

/** Load the source document; `null` when this viewer cannot open it. */
async function loadSource(documentId: string) {
  try {
    return await loadMarkdownDocument(documentId);
  } catch {
    return null;
  }
}

/** A connection to another document, with the access it was opened with. */
export type SourceConnection = {
  data: MarkdownDocumentData;
  session: CollabMarkdownSession;
  canEdit: () => boolean;
};

/**
 * Loads another document through its own sync and keeps following the viewer's
 * access to it. Without access, or once it is lost, only `placeholder` renders.
 */
export function SourceDocument(props: {
  documentId: string;
  placeholder: (state: 'loading' | 'noAccess') => JSX.Element;
  /** The loaded content must no longer be used. */
  onForget?: () => void;
  children: (source: SourceConnection) => JSX.Element;
}) {
  let disposed = false;
  let loaded: MarkdownDocumentData | null = null;
  const forget = () => {
    loaded?.source.cleanup();
    loaded = null;
    props.onForget?.();
  };
  onCleanup(() => {
    disposed = true;
    forget();
  });

  // Each connection carries the access it was opened with, so a changed
  // access level or a failed first sync opens a new connection.
  const [connection, setConnection] = createSignal(0);
  const [syncFailed, setSyncFailed] = createSignal(false);
  let generation = 0;
  // The level the server last confirmed. A reopened connection can still be
  // given a cached level (native offline contexts), so editing needs both.
  const [confirmedLevel, setConfirmedLevel] = createSignal<
    MarkdownDocumentData['userAccessLevel'] | null
  >();
  const canEdit = (data: MarkdownDocumentData) => {
    const level = confirmedLevel();
    return (
      data.permissions.canEdit &&
      (level === undefined || level === 'edit' || level === 'owner')
    );
  };
  const documentId = createMemo(() => props.documentId);
  const [document] = createResource(
    () => [documentId(), connection()] as const,
    async ([id]) => {
      const current = ++generation;
      forget();
      setSyncFailed(false);
      const data = await loadSource(id);
      // A newer load superseded this one; only the newest owns a connection.
      if (disposed || current !== generation) {
        data?.source.cleanup();
        return null;
      }
      loaded = data;
      return data;
    }
  );
  let checking = false;
  const recheck = setInterval(async () => {
    if (
      checking ||
      window.document.visibilityState !== 'visible' ||
      document.loading
    ) {
      return;
    }
    checking = true;
    try {
      const id = documentId();
      // Ask the server: cached open contexts can still carry revoked access.
      const metadata = await storageServiceClient.getDocumentMetadata({
        documentId: id,
      });
      if (disposed) return;
      if (
        metadata.isErr() &&
        !metadata.error.some((error) => ACCESS_DENIED.includes(error.code))
      ) {
        // A network failure says nothing about access; keep the connection.
        return;
      }
      const level = metadata.isOk() ? metadata.value.userAccessLevel : null;
      setConfirmedLevel(level);
      if (syncFailed() || level !== loaded?.userAccessLevel) {
        // The reopened connection must not reuse a token issued for the old
        // access level.
        queryClient.removeQueries({
          queryKey: documentLoadKeys.bundle(id).queryKey,
        });
        setConnection((count) => count + 1);
      }
    } finally {
      checking = false;
    }
  }, ACCESS_RECHECK_MS);
  onCleanup(() => clearInterval(recheck));

  return (
    <Switch fallback={props.placeholder('loading')}>
      <Match when={document.loading}>{props.placeholder('loading')}</Match>
      <Match when={document.error || document.latest === null}>
        {props.placeholder('noAccess')}
      </Match>
      <Match when={document.latest} keyed>
        {(data) => {
          const current = generation;
          const session = openSession(data, documentId(), () => {
            // A newer connection replaced this one; it is not failing.
            if (current !== generation) return;
            forget();
            setSyncFailed(true);
          });
          return (
            <Show when={!syncFailed()} fallback={props.placeholder('noAccess')}>
              {props.children({ data, session, canEdit: () => canEdit(data) })}
            </Show>
          );
        }}
      </Match>
    </Switch>
  );
}

function openSession(
  data: MarkdownDocumentData,
  documentId: string,
  onFailed: () => void
): CollabMarkdownSession {
  const loroManager = createLoroManager(MARKDOWN_LORO_SCHEMA, { documentId });
  fireAndForget(
    (async () => {
      const sync = await data.doInitialSync();
      const ingested =
        sync.isOk() &&
        (await loroManager.ingest({
          kind: 'dss',
          snapshot: sync.value.snapshot,
        }));
      if (!ingested) onFailed();
    })(),
    'source-document-initial-sync'
  );
  return {
    loroManager,
    syncSource: () => data.source,
    account: data.account,
    connectionError: () => undefined,
  };
}
