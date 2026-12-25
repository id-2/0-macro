import { t } from '@app/lib/i18n';
import { openDocument } from '@core/component/LexicalMarkdown/component/core/BlockLink';
import { openInNewSplitForMention } from '@core/util/openInNewSplit';
import type { LexicalEditor } from 'lexical';
import {
  createMemo,
  createSignal,
  getOwner,
  onCleanup,
  runWithOwner,
  Show,
} from 'solid-js';
import { blockViewParams } from '../block-view-link';
import { URL_PARAMS } from '../constants';
import { BlockReferences } from './BlockReferences';
import { BlockViews } from './BlockViews';
import { $readWorkspace } from './block-data';
import { $readBlockOutline, type OutlineBlock } from './block-outline';
import { WORKSPACE_ROW_LIMIT } from './block-query';
import { createViewRows } from './block-view-rows';
import type { BlockViewRow } from './block-views';

/** One saved view of the document in `editor`, read-only and without controls. */
export function BlockViewEmbed(props: {
  editor: LexicalEditor;
  documentId: string;
  name: string;
}) {
  const editor = props.editor;
  const [state, setState] = createSignal(editor.getEditorState());
  onCleanup(
    editor.registerUpdateListener(
      ({ editorState, dirtyElements, dirtyLeaves }) => {
        if (dirtyElements.size || dirtyLeaves.size) setState(editorState);
      }
    )
  );
  const outline = createMemo(() => state().read($readBlockOutline));
  // Compare the settings, so that an edit to the text keeps the view's place.
  const config = createMemo(
    () =>
      state()
        .read($readWorkspace)
        ?.views.find((view) => view.name === props.name)?.config,
    undefined,
    { equals: (a, b) => JSON.stringify(a) === JSON.stringify(b) }
  );
  const { rows, failed, rollupsFailed, truncated } = createViewRows({
    editor,
    documentId: props.documentId,
    outline,
    config,
  });
  // Opening reads the pane this embed sits in from the component's context.
  const owner = getOwner();
  function open(row: OutlineBlock | BlockViewRow) {
    const source = 'source' in row ? row.source : undefined;
    runWithOwner(owner, () =>
      openDocument(
        'md',
        source?.documentId ?? props.documentId,
        row.id
          ? { [URL_PARAMS.nodeId]: row.id }
          : blockViewParams(props.documentId, props.name),
        openInNewSplitForMention(false, true)
      )
    );
  }
  return (
    <Show
      when={config()}
      fallback={
        <p role="status" class="p-3 text-sm text-ink-muted">
          {t('markdownEditor.wsViewMissing', { name: props.name })}
        </p>
      }
    >
      {(options) => (
        <BlockReferences
          editor={editor}
          rows={outline()}
          onOpen={open}
          canEdit={false}
          allowLinks={false}
        >
          <Show when={failed()}>
            <p role="alert" class="px-3 py-2 text-xs text-failure-ink">
              {t('markdownEditor.viewScopeFailed')}
            </p>
          </Show>
          <Show when={rollupsFailed()}>
            <p role="alert" class="px-3 py-2 text-xs text-failure-ink">
              {t('markdownEditor.rollupsFailed')}
            </p>
          </Show>
          <Show when={truncated()}>
            <p class="px-3 py-2 text-xs text-ink-muted">
              {t('markdownEditor.viewScopeTruncated', {
                count: WORKSPACE_ROW_LIMIT,
              })}
            </p>
          </Show>
          <BlockViews rows={rows()} config={options()} onOpen={open} />
        </BlockReferences>
      )}
    </Show>
  );
}
