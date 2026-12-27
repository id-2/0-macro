import { t } from '@app/lib/i18n';
import { $collectNestedGroup } from '@core/component/LexicalMarkdown/plugins/draggable-block/draggableBlockPlugin';
import { toast } from '@core/component/Toast/Toast';
import { createHotkeyGroup, registerHotkey } from '@core/hotkey/hotkeys';
import { TOKENS } from '@core/hotkey/tokens';
import { copyPendingText } from '@core/util/dataTransfer';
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
  type ListNode,
} from '@lexical/list';
import { $findMatchingParent } from '@lexical/utils';
import { $getId } from '@rox-one/lexical-core/plugins/nodeIdPlugin';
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
  HISTORY_PUSH_TAG,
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

/** The block the selected text starts in, when it can be registered as an
 * object. */
export function $selectionStartObject():
  | { nodeId: string; kind: DocumentObjectKind }
  | undefined {
  const selection = $getSelection();
  if (!$isRangeSelection(selection)) return;
  const start = selection.isBackward() ? selection.focus : selection.anchor;
  const block = $findMatchingParent(
    start.getNode(),
    (node) =>
      $isListItemNode(node) || $isRootNode(node.getParent() ?? undefined)
  );
  const kind = block && $blockObjectKind(block);
  const nodeId = block && $getId(block);
  return kind && nodeId ? { nodeId, kind } : undefined;
}

/** Whether a block converts to a task: a top-level paragraph, or an item of a
 * top-level list that is not one already. */
export function $canConvertToTask(node: LexicalNode) {
  if ($isParagraphNode(node)) return $isRootNode(node.getParent());
  if (!$isListItemNode(node) || $blockObjectKind(node) !== 'list_item') {
    return false;
  }
  const list = node.getParent();
  return (
    $isListNode(list) &&
    $isRootNode(list.getParent()) &&
    node.getIndent() === 0 &&
    !node.getChildren().every($isListNode)
  );
}

/** Move a top-level list item, with the items nested under it, into a
 * checklist of its own between the items before and after it, so its
 * siblings keep their list type, numbering and identity. */
function $moveIntoChecklist(item: ListItemNode) {
  const list = item.getParentOrThrow<ListNode>();
  const group = $collectNestedGroup(item);
  const after = group[group.length - 1].getNextSiblings();
  const checklist = $createListNode('check');
  list.insertAfter(checklist);
  checklist.append(...group);
  if (after.length > 0) {
    const first = after[0];
    const start = $isListItemNode(first) ? first.getValue() : 1;
    checklist.insertAfter(
      $createListNode(list.getListType(), start).append(...after)
    );
  }
  if (list.getChildrenSize() === 0) list.remove();
  item.setChecked(false);
}

/**
 * Turn one block into a checklist item that keeps its block id and its
 * properties, so its object, permanent link, references and discussions stay
 * with it. See `$canConvertToTask` for which blocks convert; a task stays as
 * it is. Returns the task's id, or undefined when the block cannot convert or
 * the editor is read-only.
 */
export function convertBlockToTask(editor: LexicalEditor, key: NodeKey) {
  let itemKey: NodeKey | undefined;
  let nodeId: string | undefined;
  editor.update(
    () => {
      // AI generation marks the editor read-only without disabling it.
      if (
        !editor.isEditable() ||
        editor.getRootElement()?.getAttribute('aria-readonly') === 'true'
      ) {
        return;
      }
      const node = $getNodeByKey(key);
      const id = node && $getId(node);
      if (!node || !id) return;
      if ($blockObjectKind(node) === 'task') {
        nodeId = id;
      } else if (!$canConvertToTask(node)) {
        return;
      } else if ($isListItemNode(node)) {
        $moveIntoChecklist(node);
        nodeId = id;
      } else if ($isParagraphNode(node)) {
        const item = $createListItemNode(false);
        // Tags, fields, board position and the id live in the node's state.
        item.updateFromJSON({ ...item.exportJSON(), $: node.exportJSON().$ });
        item.setFormat(node.getFormatType());
        item.setDirection(node.getDirection());
        item.append(...node.getChildren());
        node.replace($createListNode('check').append(item));
        itemKey = item.getKey();
      }
    },
    { discrete: true, tag: HISTORY_PUSH_TAG }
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

const registrations = new Map<string, Promise<unknown>>();

/**
 * Register a block as an object, or record its current kind. Requests for
 * one block go out one after another, so a link copied just before the block
 * converted cannot land last and put back its old kind.
 */
export function registerBlockObject(
  documentId: string,
  target: { nodeId: string; kind: DocumentObjectKind }
) {
  const key = `${documentId}\n${target.nodeId}`;
  const send = () =>
    storageServiceClient.registerDocumentObject({ documentId, ...target });
  // A request that threw must not hold back the ones after it.
  const request = (registrations.get(key) ?? Promise.resolve()).then(
    send,
    send
  );
  registrations.set(key, request);
  const settle = () => {
    if (registrations.get(key) === request) registrations.delete(key);
  };
  request.then(settle, settle);
  return request;
}

/** Record a converted block's new kind; say so when that fails. */
export async function registerTask(documentId: string, nodeId: string) {
  const result = await registerBlockObject(documentId, {
    nodeId,
    kind: 'task',
  });
  if (result.isErr()) toast.failure(t('markdownEditor.convertToTaskFailed'));
}

let latestCopy = 0;

/** Register a block as an object and copy its permanent link, saying when
 * either fails. The copy starts at once, to keep the keypress's permission to
 * write the clipboard; a later copy supersedes one still waiting for its id. */
export async function copyBlockPermalink(
  documentId: string,
  target: { nodeId: string; kind: DocumentObjectKind }
) {
  const copy = ++latestCopy;
  let registered = true;
  const url = registerBlockObject(documentId, target).then((result) => {
    if (result.isErr()) {
      registered = false;
      throw result.error;
    }
    if (copy !== latestCopy) throw new Error('superseded');
    return `${getWebOrigin()}/app/block/${result.value.objectId}`;
  });
  // Handled here too, for when no clipboard waits on it.
  const settled = url.catch(() => undefined);
  const copied = await copyPendingText(url);
  await settled;
  if (copy !== latestCopy) return;
  if (copied) toast.success(t('common.copied'));
  else if (!registered)
    toast.failure(t('markdownEditor.outlinePermalinkFailed'));
  else toast.failure(t('markdownEditor.outlinePermalinkCopyFailed'));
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
