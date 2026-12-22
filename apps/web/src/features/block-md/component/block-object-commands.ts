import { t } from '@app/lib/i18n';
import { NODE_TRANSFORM } from '@core/component/LexicalMarkdown/plugins/node-transform/nodeTransformPlugin';
import { createHotkeyGroup, registerHotkey } from '@core/hotkey/hotkeys';
import { TOKENS } from '@core/hotkey/tokens';
import { fireAndForget } from '@core/util/fireAndForget';
import { getWebOrigin } from '@core/util/webOrigin';
import Permalink from '@icon/system/regular/link.svg';
import ListChecks from '@icon/system/regular/list-checks.svg';
import { $isListItemNode, $isListNode } from '@lexical/list';
import { $findMatchingParent } from '@lexical/utils';
import { $getId, $setId } from '@rox-one/lexical-core/plugins/nodeIdPlugin';
import {
  type DocumentObjectKind,
  storageServiceClient,
} from '@service-storage/client';
import {
  $getSelection,
  $isRangeSelection,
  $isRootNode,
  type LexicalEditor,
  type LexicalNode,
} from 'lexical';
import { $blockObjectKind } from './outline-edit';

/** The block the caret is in: its list item, or its top-level block. */
export function $selectedBlock(): LexicalNode | undefined {
  const selection = $getSelection();
  if (!$isRangeSelection(selection)) return;
  return (
    $findMatchingParent(
      selection.anchor.getNode(),
      (node) =>
        $isListItemNode(node) || $isRootNode(node.getParent() ?? undefined)
    ) ?? undefined
  );
}

/**
 * Turn the block at the caret into a checklist item, keeping its block id so
 * its permanent link, references and discussions stay with it. Returns the
 * task's id and kind, or undefined when there is no block to convert.
 */
export function convertSelectedBlockToTask(editor: LexicalEditor) {
  const before = editor.getEditorState().read(() => {
    const block = $selectedBlock();
    return block && { id: $getId(block), task: $blockObjectKind(block) };
  });
  if (!before) return;
  if (before.task !== 'task')
    editor.dispatchCommand(NODE_TRANSFORM, 'list-check');
  let converted: { nodeId: string; kind: DocumentObjectKind } | undefined;
  editor.update(
    () => {
      const block = $selectedBlock();
      if (!$isListItemNode(block) || !$isListNode(block.getParent())) return;
      if (before.id && $getId(block) !== before.id) $setId(block, before.id);
      const id = $getId(block);
      if (id) converted = { nodeId: id, kind: 'task' };
    },
    { discrete: true }
  );
  return converted;
}

/**
 * Keyboard commands for the block at the caret: convert it to a task (kept as
 * the same object) and copy its permanent link. Editors only.
 */
export function registerBlockObjectCommands(
  scopeId: string,
  getEditor: () => LexicalEditor | undefined,
  documentId: () => string,
  condition: () => boolean
) {
  const group = createHotkeyGroup();
  const editable = () => !!getEditor()?.isEditable() && condition();
  const shared = {
    scopeId,
    runWithInputFocused: true,
    hide: () => !editable(),
    condition: editable,
  } as const;
  registerHotkey({
    ...shared,
    hotkeyToken: TOKENS.md.convertToTask,
    hotkey: 'opt+cmd+t',
    description: () => t('markdownEditor.convertToTask'),
    icon: ListChecks,
    keyDownHandler: () => {
      const editor = getEditor();
      const task = editor && convertSelectedBlockToTask(editor);
      if (!task) return false;
      fireAndForget(
        storageServiceClient.registerDocumentObject({
          documentId: documentId(),
          ...task,
        }),
        'block-object-convert'
      );
      return true;
    },
  }).withGroup(group);
  registerHotkey({
    ...shared,
    hotkeyToken: TOKENS.md.copyBlockPermalink,
    hotkey: 'opt+cmd+l',
    description: () => t('markdownEditor.outlinePermalink'),
    icon: Permalink,
    keyDownHandler: () => {
      const editor = getEditor();
      if (!editor) return false;
      fireAndForget(
        copySelectedBlockPermalink(editor, documentId()),
        'block-object-permalink'
      );
      return true;
    },
  }).withGroup(group);
  return group;
}

/** Register the block at the caret as an object and copy its permanent link. */
export async function copySelectedBlockPermalink(
  editor: LexicalEditor,
  documentId: string
) {
  const target = editor.getEditorState().read(() => {
    const block = $selectedBlock();
    const kind = block && $blockObjectKind(block);
    const nodeId = block && $getId(block);
    return kind && nodeId ? { nodeId, kind } : undefined;
  });
  if (!target) return false;
  const result = await storageServiceClient.registerDocumentObject({
    documentId,
    ...target,
  });
  if (result.isErr()) return false;
  await navigator.clipboard.writeText(
    `${getWebOrigin()}/app/block/${result.value.objectId}`
  );
  return true;
}
