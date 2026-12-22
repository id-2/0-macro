import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { createHotkeyGroup, registerHotkey } from '@core/hotkey/hotkeys';
import { TOKENS } from '@core/hotkey/tokens';
import { fireAndForget } from '@core/util/fireAndForget';
import { getWebOrigin } from '@core/util/webOrigin';
import Permalink from '@icon/system/regular/link.svg';
import ListChecks from '@icon/system/regular/list-checks.svg';
import {
  $createListItemNode,
  $createListNode,
  $isListItemNode,
  $isListNode,
  type ListItemNode,
} from '@lexical/list';
import { $findMatchingParent } from '@lexical/utils';
import { $getId, $setId } from '@rox-one/lexical-core/plugins/nodeIdPlugin';
import {
  type DocumentObjectKind,
  storageServiceClient,
} from '@service-storage/client';
import {
  $getNodeByKey,
  $getSelection,
  $isParagraphNode,
  $isRangeSelection,
  $isRootNode,
  type LexicalEditor,
  type LexicalNode,
  type NodeKey,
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

/** Move a top-level list item into a checklist of its own, between the items
 * before and after it, so its siblings keep their list type and identity. */
function $moveIntoChecklist(item: ListItemNode) {
  const list = item.getParent();
  if (!$isListNode(list) || !$isRootNode(list.getParent())) return false;
  const after = item.getNextSiblings();
  const checklist = $createListNode('check');
  list.insertAfter(checklist);
  checklist.append(item);
  if (after.length > 0) {
    checklist.insertAfter($createListNode(list.getListType()).append(...after));
  }
  if (list.getChildrenSize() === 0) list.remove();
  item.setChecked(false);
  return true;
}

/**
 * Turn one block into a checklist item that keeps its block id, so its
 * object, permanent link, references and discussions stay with it. Only a
 * top-level paragraph or list item converts; a task stays as it is. Returns
 * the task's id, or undefined when the block cannot convert.
 */
export function convertBlockToTask(editor: LexicalEditor, key: NodeKey) {
  let itemKey: NodeKey | undefined;
  let nodeId: string | undefined;
  editor.update(
    () => {
      const node = $getNodeByKey(key);
      const id = node && $getId(node);
      if (!node || !id) return;
      if ($blockObjectKind(node) === 'task') {
        nodeId = id;
      } else if ($isListItemNode(node)) {
        if ($moveIntoChecklist(node)) nodeId = id;
      } else if ($isParagraphNode(node) && $isRootNode(node.getParent())) {
        const item = $createListItemNode(false).append(...node.getChildren());
        node.replace($createListNode('check').append(item));
        $setId(item, id);
        itemKey = item.getKey();
      }
    },
    { discrete: true }
  );
  if (!itemKey) return nodeId;
  // Report the id the item committed with, which the id plugin may change.
  const committed = itemKey;
  return (
    editor.getEditorState().read(() => {
      const item = $getNodeByKey(committed);
      return item ? $getId(item) : null;
    }) ?? undefined
  );
}

/** Record a converted block's new kind; say so when that fails. */
export async function registerTask(documentId: string, nodeId: string) {
  const result = await storageServiceClient.registerDocumentObject({
    documentId,
    nodeId,
    kind: 'task',
  });
  if (result.isErr()) toast.failure(t('markdownEditor.convertToTaskFailed'));
}

/** Register a block as an object and copy its permanent link, saying when
 * either fails. */
export async function copyBlockPermalink(
  documentId: string,
  target: { nodeId: string; kind: DocumentObjectKind }
) {
  const result = await storageServiceClient.registerDocumentObject({
    documentId,
    ...target,
  });
  if (result.isErr()) {
    toast.failure(t('markdownEditor.outlinePermalinkFailed'));
    return;
  }
  const url = `${getWebOrigin()}/app/block/${result.value.objectId}`;
  try {
    await navigator.clipboard.writeText(url);
    toast.success(t('common.copied'));
  } catch {
    toast.failure(t('markdownEditor.outlinePermalinkCopyFailed'));
  }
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
      const key = editor
        ?.getEditorState()
        .read(() => $selectedBlock()?.getKey());
      const nodeId = editor && key && convertBlockToTask(editor, key);
      if (!nodeId) return false;
      fireAndForget(registerTask(documentId(), nodeId), 'block-object-convert');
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
      const target = getEditor()
        ?.getEditorState()
        .read(() => {
          const block = $selectedBlock();
          const kind = block && $blockObjectKind(block);
          const nodeId = block && $getId(block);
          return kind && nodeId ? { nodeId, kind } : undefined;
        });
      if (!target) return false;
      fireAndForget(
        copyBlockPermalink(documentId(), target),
        'block-object-permalink'
      );
      return true;
    },
  }).withGroup(group);
  return group;
}
