import {
  loadMarkdownDocument,
  type MarkdownDocumentData,
} from '@app/features/block-md/queries/markdown-document';
import { useQuickAccessEntities } from '@app/features/property/editors/selectors/entityUtils';
import { t } from '@app/lib/i18n';
import {
  type CollabMarkdownControls,
  CollabMarkdownEditor,
} from '@core/collab-surface/CollabMarkdownEditor';
import { fireAndForget } from '@core/util/fireAndForget';
import { createLoroManager } from '@rox-one/collaboration/collab/manager';
import { MARKDOWN_LORO_SCHEMA } from '@rox-one/lexical-core/markdown-loro-schema';
import { storageServiceClient } from '@service-storage/client';
import { Button } from '@ui';
import {
  createMemo,
  createResource,
  createSignal,
  For,
  Match,
  onCleanup,
  Show,
  Switch,
} from 'solid-js';
import {
  $pickableBlocks,
  type PickableBlock,
} from '../../plugins/synced-block/pickableBlocks';

const inputClass =
  'w-full rounded-md border border-edge bg-transparent px-2 py-1 text-sm outline-none focus:border-accent';

/**
 * Choose the block a draft synced block embeds: search documents, then
 * search the blocks of the chosen one. Picking registers the block as a
 * document object (which needs edit access to its document) and hands back
 * the object's id.
 */
export function SyncedBlockPicker(props: {
  /** The host document, which cannot embed its own blocks. */
  hostDocumentId?: string;
  onPick: (objectId: string) => void;
}) {
  const [documentId, setDocumentId] = createSignal<string>();
  return (
    <div class="flex flex-col gap-2 px-3 pb-3 pt-1">
      <Show
        when={documentId()}
        fallback={
          <DocumentSearch
            hostDocumentId={props.hostDocumentId}
            onPick={setDocumentId}
          />
        }
      >
        {(id) => (
          <BlockSearch
            documentId={id()}
            onBack={() => setDocumentId(undefined)}
            onPick={props.onPick}
          />
        )}
      </Show>
    </div>
  );
}

/** Search the markdown documents the user can open, except the host. */
export function DocumentSearch(props: {
  hostDocumentId?: string;
  /** Take the focus on opening. The `autofocus` attribute is ignored once the
   *  page has had focus, and typing would then run keyboard shortcuts. */
  focusOnOpen?: boolean;
  onPick: (documentId: string) => void;
}) {
  const [query, setQuery] = createSignal('');
  const documents = useQuickAccessEntities(() => 'DOCUMENT' as const, query);
  const markdown = createMemo(() =>
    documents
      .items()
      .filter(
        (item) =>
          item.data.fileType === 'md' && item.data.id !== props.hostDocumentId
      )
      .slice(0, 8)
  );
  return (
    <>
      <input
        ref={(element) => {
          if (props.focusOnOpen) queueMicrotask(() => element.focus());
        }}
        class={inputClass}
        placeholder={t('syncedBlock.searchDocuments')}
        aria-label={t('syncedBlock.searchDocuments')}
        value={query()}
        onInput={(event) => setQuery(event.currentTarget.value)}
        autofocus
      />
      <ul class="flex flex-col">
        <For
          each={markdown()}
          fallback={
            <li class="px-2 py-1 text-sm text-ink-muted">
              {documents.isLoading()
                ? t('syncedBlock.loading')
                : t('syncedBlock.noDocuments')}
            </li>
          }
        >
          {(item) => (
            <li>
              <button
                type="button"
                class="w-full truncate rounded px-2 py-1 text-left text-sm hover:bg-hover"
                onClick={() => props.onPick(item.data.id)}
              >
                {item.data.name || t('syncedBlock.untitled')}
              </button>
            </li>
          )}
        </For>
      </ul>
    </>
  );
}

async function loadDocument(documentId: string) {
  try {
    return await loadMarkdownDocument(documentId);
  } catch {
    return null;
  }
}

function BlockSearch(props: {
  documentId: string;
  onBack: () => void;
  onPick: (objectId: string) => void;
}) {
  let disposed = false;
  let loaded: MarkdownDocumentData | null = null;
  onCleanup(() => {
    disposed = true;
    loaded?.source.cleanup();
  });
  const [document] = createResource(
    () => props.documentId,
    async (documentId) => {
      const data = await loadDocument(documentId);
      if (disposed) data?.source.cleanup();
      else loaded = data;
      return data;
    }
  );
  return (
    <>
      <Button
        variant="ghost"
        size="sm"
        class="self-start"
        onClick={props.onBack}
      >
        {t('syncedBlock.back')}
      </Button>
      <Switch
        fallback={
          <p class="text-sm text-ink-muted">{t('syncedBlock.loading')}</p>
        }
      >
        <Match when={document.error || document.latest === null}>
          <p class="text-sm text-ink-muted">{t('syncedBlock.cannotOpen')}</p>
        </Match>
        <Match when={document.latest} keyed>
          {(data) => (
            <BlockList
              documentId={props.documentId}
              data={data}
              onPick={props.onPick}
            />
          )}
        </Match>
      </Switch>
    </>
  );
}

function BlockList(props: {
  documentId: string;
  data: MarkdownDocumentData;
  onPick: (objectId: string) => void;
}) {
  const loroManager = createLoroManager(MARKDOWN_LORO_SCHEMA, {
    documentId: props.documentId,
  });
  const [syncFailed, setSyncFailed] = createSignal(false);
  fireAndForget(
    (async () => {
      const sync = await props.data.doInitialSync();
      if (sync.isErr()) {
        setSyncFailed(true);
        return;
      }
      const ingested = await loroManager.ingest({
        kind: 'dss',
        snapshot: sync.value.snapshot,
      });
      if (!ingested) setSyncFailed(true);
    })(),
    'synced-block-picker-sync'
  );
  const [query, setQuery] = createSignal('');
  const [blocks, setBlocks] = createSignal<PickableBlock[]>();
  const [error, setError] = createSignal<'needsEdit' | 'pickFailed'>();
  let controls!: CollabMarkdownControls;

  const read = () => {
    const editor = controls.getLexical();
    setBlocks(editor.read(() => $pickableBlocks(query())));
  };

  const pick = async (block: PickableBlock) => {
    setError();
    const result = await storageServiceClient.registerDocumentObject({
      documentId: props.documentId,
      nodeId: block.nodeId,
      kind: block.kind,
    });
    if (result.isOk()) {
      props.onPick(result.value.objectId);
      return;
    }
    // UNAUTHORIZED is an expired session, not missing edit access.
    const denied = result.error.some((failure) => failure.code === 'FORBIDDEN');
    setError(denied ? 'needsEdit' : 'pickFailed');
  };

  return (
    <>
      {/* Read-only and hidden: it only supplies the document's blocks. */}
      <div class="hidden">
        <CollabMarkdownEditor
          sourceId={props.documentId}
          sourceBlockName="md"
          session={{
            loroManager,
            syncSource: () => props.data.source,
            account: props.data.account,
            connectionError: () => undefined,
          }}
          canEdit={() => false}
          namespace="synced-block-picker"
          onControls={(next) => {
            controls = next;
          }}
          onReady={() => {
            read();
            onCleanup(controls.getLexical().registerUpdateListener(read));
          }}
        />
      </div>
      <input
        class={inputClass}
        placeholder={t('syncedBlock.searchBlocks')}
        aria-label={t('syncedBlock.searchBlocks')}
        value={query()}
        onInput={(event) => {
          setQuery(event.currentTarget.value);
          if (blocks()) read();
        }}
        autofocus
      />
      <Show when={error()}>
        {(message) => (
          <p class="text-sm text-alert-ink">
            {message() === 'needsEdit'
              ? t('syncedBlock.needsEdit')
              : t('syncedBlock.pickFailed')}
          </p>
        )}
      </Show>
      <ul class="flex max-h-64 flex-col overflow-y-auto">
        <For
          each={blocks()}
          fallback={
            <li class="px-2 py-1 text-sm text-ink-muted">
              {syncFailed()
                ? t('syncedBlock.cannotOpen')
                : blocks()
                  ? t('syncedBlock.noBlocks')
                  : t('syncedBlock.loading')}
            </li>
          }
        >
          {(block) => (
            <li>
              <button
                type="button"
                class="w-full truncate rounded px-2 py-1 text-left text-sm hover:bg-hover"
                onClick={() => fireAndForget(pick(block), 'synced-block-pick')}
              >
                {block.text || t('syncedBlock.untitled')}
              </button>
            </li>
          )}
        </For>
      </ul>
    </>
  );
}
