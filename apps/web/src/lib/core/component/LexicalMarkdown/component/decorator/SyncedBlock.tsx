import { URL_PARAMS } from '@app/features/block-md/constants';
import {
  loadMarkdownDocument,
  type MarkdownDocumentData,
} from '@app/features/block-md/queries/markdown-document';
import { t } from '@app/lib/i18n';
import { useMaybeBlockId } from '@core/block';
import {
  type CollabMarkdownControls,
  CollabMarkdownEditor,
} from '@core/collab-surface/CollabMarkdownEditor';
import type { CollabMarkdownSession } from '@core/collab-surface/types';
import { fireAndForget } from '@core/util/fireAndForget';
import Trash from '@icon/system/regular/x.svg';
import { queryClient } from '@queries/client';
import { documentLoadKeys } from '@queries/storage/documentLoad/keys';
import { createLoroManager } from '@rox-one/collaboration/collab/manager';
import {
  $isSyncedBlockNode,
  DRAFT_OBJECT_ID,
  type SyncedBlockDecoratorProps,
  setSyncedBlockContent,
} from '@rox-one/lexical-core';
import { MARKDOWN_LORO_SCHEMA } from '@rox-one/lexical-core/markdown-loro-schema';
import {
  type DocumentObject,
  storageServiceClient,
} from '@service-storage/client';
import { Button } from '@ui';
import { $getNodeByKey } from 'lexical';
import {
  createContext,
  createMemo,
  createResource,
  createSignal,
  Match,
  onCleanup,
  Show,
  Switch,
  useContext,
} from 'solid-js';
import { LexicalWrapperContext } from '../../context/LexicalWrapperContext';
import { removeNodeAndRestoreSelection } from '../../plugins/shared/removeNodeAndRestoreSelection';
import {
  registerSyncedBlockScope,
  type SyncedBlockScopeState,
} from '../../plugins/synced-block/syncedBlockScope';
import { BlockLink } from '../core/BlockLink';
import { SyncedBlockPicker } from './SyncedBlockPicker';

/** How often a mounted embed rechecks that its viewer can still read it. */
const ACCESS_RECHECK_MS = 30_000;
/**
 * Errors meaning this viewer can no longer open the source document. An
 * UNAUTHORIZED session refresh failure can also appear offline, so it is not
 * one.
 */
const ACCESS_DENIED: readonly string[] = ['FORBIDDEN', 'NOT_FOUND'];

/** Objects of the synced blocks this one is rendered inside, to stop loops. */
const SyncedBlockAncestors = createContext<readonly string[]>([]);

function Placeholder(props: { message: string; objectId: string }) {
  return (
    <div class="px-3 py-2 text-sm text-ink-muted">
      <p>{props.message}</p>
      <p class="text-xs text-ink-placeholder">{props.objectId}</p>
    </div>
  );
}

/**
 * The embed of a registered block from another document. It reads the source
 * block live and edits it in place through the source document's own sync, so
 * the host keeps only the object's id. Everything follows the source's access:
 * a viewer who cannot read the source sees a placeholder naming only the
 * object, and only people who can edit the source can edit the embed.
 */
export function SyncedBlock(props: SyncedBlockDecoratorProps) {
  const host = useContext(LexicalWrapperContext);
  const ancestors = useContext(SyncedBlockAncestors);
  const hostDocumentId = useMaybeBlockId();
  const isDraft = () => props.objectId === DRAFT_OBJECT_ID;
  const [hostEditable, setHostEditable] = createSignal(
    host?.editor.isEditable() ?? false
  );
  if (host) {
    onCleanup(
      host.editor.registerEditableListener((editable) => {
        setHostEditable(editable);
      })
    );
  }

  // Load only once the embed is on screen: a source document scoped to one
  // block still renders its other blocks hidden, and its embeds must not open
  // their own sources.
  const [visible, setVisible] = createSignal(false);
  const mount = (element: HTMLElement) => {
    // Files are not dropped into an embed: the source editor would place
    // them beside the block, out of view, and the host must not take them.
    element.addEventListener(
      'drop',
      (event) => {
        event.preventDefault();
        event.stopPropagation();
      },
      { capture: true }
    );
    const observer = new IntersectionObserver((entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return;
      setVisible(true);
      observer.disconnect();
    });
    observer.observe(element);
    onCleanup(() => observer.disconnect());
  };

  const [object, { refetch }] = createResource(
    () =>
      visible() && !isDraft() && !ancestors.includes(props.objectId)
        ? props.objectId
        : undefined,
    async (
      objectId,
      { value }: { value: DocumentObject | null | undefined }
    ): Promise<DocumentObject | null> => {
      const result = await storageServiceClient.getDocumentObject({
        objectId,
      });
      if (result.isOk()) return result.value;
      // A network failure while rechecking keeps what this viewer already had.
      const denied = result.error.some((error) =>
        ACCESS_DENIED.includes(error.code)
      );
      return denied ? null : (value ?? null);
    }
  );
  // Recheck access while mounted, so a revoked viewer loses the content (and
  // its export) without reopening the host.
  const recheck = setInterval(() => {
    if (document.visibilityState === 'visible' && !isDraft()) refetch();
  }, ACCESS_RECHECK_MS);
  onCleanup(() => clearInterval(recheck));

  return (
    <div
      ref={mount}
      class="relative my-2 rounded-md border border-edge border-l-2 border-l-accent bg-panel/40"
      contentEditable={false}
      data-synced-block-embed
    >
      <div class="flex items-center gap-2 px-3 pt-1.5 text-xs text-ink-muted select-none">
        <span class="font-medium">{t('syncedBlock.label')}</span>
        <Show when={object.latest}>
          {(found) => (
            <BlockLink
              blockOrFileName="md"
              id={found().documentId}
              params={{ [URL_PARAMS.nodeId]: found().nodeId }}
            >
              <span class="cursor-pointer underline hover:text-ink">
                {t('syncedBlock.openSource')}
              </span>
            </BlockLink>
          )}
        </Show>
        <Show when={hostEditable() && host}>
          {(wrapper) => (
            <Button
              variant="ghost"
              class="ml-auto size-6 p-0 border-0 bg-transparent hover:bg-hover"
              tooltip={t('syncedBlock.remove')}
              on:mousedown={(event: MouseEvent) => {
                event.preventDefault();
                event.stopPropagation();
                removeNodeAndRestoreSelection(wrapper().editor, props.key);
              }}
            >
              <Trash class="size-3.5" />
            </Button>
          )}
        </Show>
      </div>
      <Switch
        fallback={
          <Placeholder
            message={t('syncedBlock.loading')}
            objectId={props.objectId}
          />
        }
      >
        <Match when={isDraft()}>
          <Show
            when={hostEditable() && host}
            fallback={
              <Placeholder message={t('syncedBlock.notChosen')} objectId="" />
            }
          >
            {(wrapper) => (
              <SyncedBlockPicker
                hostDocumentId={hostDocumentId}
                onPick={(objectId) =>
                  wrapper().editor.update(() => {
                    const node = $getNodeByKey(props.key);
                    if ($isSyncedBlockNode(node)) node.setObjectId(objectId);
                  })
                }
              />
            )}
          </Show>
        </Match>
        <Match when={ancestors.includes(props.objectId)}>
          <Placeholder
            message={t('syncedBlock.loop')}
            objectId={props.objectId}
          />
        </Match>
        <Match when={object.error || object.latest === null}>
          <Placeholder
            message={t('syncedBlock.noAccess')}
            objectId={props.objectId}
          />
        </Match>
        <Match when={object.latest}>
          {(found) => (
            <SyncedBlockAncestors.Provider
              value={[...ancestors, props.objectId]}
            >
              <SyncedBlockSource object={found()} />
            </SyncedBlockAncestors.Provider>
          )}
        </Match>
      </Switch>
    </div>
  );
}

/** Load the source document; `null` when this viewer cannot open it. */
async function loadSource(documentId: string) {
  try {
    return await loadMarkdownDocument(documentId);
  } catch {
    return null;
  }
}

function SyncedBlockSource(props: { object: DocumentObject }) {
  const reader = {};
  let disposed = false;
  let loaded: MarkdownDocumentData | null = null;
  const forget = () => {
    loaded?.source.cleanup();
    loaded = null;
    setSyncedBlockContent(props.object.objectId, reader, undefined);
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
  // Each access recheck refetches the object; only its document matters here.
  const documentId = createMemo(() => props.object.documentId);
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
    <Switch
      fallback={
        <Placeholder
          message={t('syncedBlock.loading')}
          objectId={props.object.objectId}
        />
      }
    >
      <Match when={document.loading}>
        <Placeholder
          message={t('syncedBlock.loading')}
          objectId={props.object.objectId}
        />
      </Match>
      <Match when={document.error || document.latest === null}>
        <Placeholder
          message={t('syncedBlock.noAccess')}
          objectId={props.object.objectId}
        />
      </Match>
      <Match when={document.latest} keyed>
        {(data) => {
          const current = generation;
          return (
            <SourceBlockEditor
              object={props.object}
              data={data}
              reader={reader}
              canEdit={() => canEdit(data)}
              syncFailed={syncFailed()}
              onSyncFailed={() => {
                // A newer connection replaced this one; it is not failing.
                if (current !== generation) return;
                forget();
                setSyncFailed(true);
              }}
            />
          );
        }}
      </Match>
    </Switch>
  );
}

function SourceBlockEditor(props: {
  object: DocumentObject;
  data: MarkdownDocumentData;
  reader: object;
  canEdit: () => boolean;
  syncFailed: boolean;
  onSyncFailed: () => void;
}) {
  const { object, data, reader } = props;
  const loroManager = createLoroManager(MARKDOWN_LORO_SCHEMA, {
    documentId: object.documentId,
  });
  const session: CollabMarkdownSession = {
    loroManager,
    syncSource: () => data.source,
    connectionError: () => undefined,
  };
  fireAndForget(
    (async () => {
      const sync = await data.doInitialSync();
      const ingested =
        sync.isOk() &&
        (await loroManager.ingest({
          kind: 'dss',
          snapshot: sync.value.snapshot,
        }));
      if (!ingested) props.onSyncFailed();
    })(),
    'synced-block-initial-sync'
  );

  const [state, setState] = createSignal<SyncedBlockScopeState>();
  const onScope = (next: SyncedBlockScopeState) => {
    setState(next);
    setSyncedBlockContent(
      object.objectId,
      reader,
      next.status === 'ready' ? next.markdown : undefined
    );
  };

  let controls!: CollabMarkdownControls;

  return (
    <Show
      when={!props.syncFailed}
      fallback={
        <Placeholder
          message={t('syncedBlock.noAccess')}
          objectId={object.objectId}
        />
      }
    >
      <Show when={state()?.status === 'missing'}>
        <Placeholder
          message={t('syncedBlock.deleted')}
          objectId={object.objectId}
        />
      </Show>
      <div
        class="px-3 pb-2"
        classList={{ hidden: state()?.status !== 'ready' }}
      >
        <CollabMarkdownEditor
          sourceId={object.documentId}
          sourceBlockName="md"
          session={session}
          canEdit={props.canEdit}
          namespace="synced-block"
          label={t('syncedBlock.editorLabel')}
          onControls={(next) => {
            controls = next;
          }}
          onReady={() => {
            onCleanup(
              registerSyncedBlockScope(controls.getLexical(), {
                nodeId: object.nodeId,
                nodeKeyForId: controls.nodeKeyForId,
                isInlineMenuOpen: controls.isInlineMenuOpen,
                onChange: onScope,
              })
            );
          }}
        />
      </div>
      <Show when={!state()}>
        <Placeholder
          message={t('syncedBlock.loading')}
          objectId={object.objectId}
        />
      </Show>
    </Show>
  );
}
