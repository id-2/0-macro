import { $dfs, mergeRegister } from '@lexical/utils';
import { $getId } from '@rox-one/lexical-core/plugins/nodeIdPlugin';
import { $blockAsMarkdown } from '@rox-one/lexical-core/utils/block-markdown';
import {
  $createNodeSelection,
  $getNodeByKey,
  $getSelection,
  $isDecoratorNode,
  $isElementNode,
  $isNodeSelection,
  $isRangeSelection,
  $isTextNode,
  $setSelection,
  COMMAND_PRIORITY_CRITICAL,
  DELETE_CHARACTER_COMMAND,
  DELETE_LINE_COMMAND,
  DELETE_WORD_COMMAND,
  INSERT_LINE_BREAK_COMMAND,
  INSERT_PARAGRAPH_COMMAND,
  KEY_BACKSPACE_COMMAND,
  KEY_DELETE_COMMAND,
  KEY_ENTER_COMMAND,
  type LexicalEditor,
  type LexicalNode,
  type NodeKey,
  PASTE_COMMAND,
  type PointType,
  SELECT_ALL_COMMAND,
} from 'lexical';

/** What an embed shows of its source block. */
export type SyncedBlockScopeState =
  | { status: 'ready'; markdown: string }
  | { status: 'missing' };

export type SyncedBlockScopeOptions = {
  /** The source block's durable node id. */
  nodeId: string;
  /** Fast lookup of the block's current node key, when the editor keeps one. */
  nodeKeyForId?: (nodeId: string) => NodeKey | undefined;
  /** Whether an inline menu (mentions, emoji) owns Enter right now. */
  isInlineMenuOpen?: () => boolean;
  /** Called after every change with what the embed shows. */
  onChange: (state: SyncedBlockScopeState) => void;
};

/** The block with this durable node id in the active editor state. */
export function $findBlockById(
  nodeId: string,
  nodeKeyForId?: (nodeId: string) => NodeKey | undefined
): LexicalNode | null {
  const key = nodeKeyForId?.(nodeId);
  const known = key ? $getNodeByKey(key) : null;
  if (known?.isAttached() && $getId(known) === nodeId) return known;
  for (const { node } of $dfs()) {
    if ($getId(node) === nodeId) return node;
  }
  return null;
}

function $inBlock(block: LexicalNode, node: LexicalNode) {
  return node.is(block) || ($isElementNode(block) && block.isParentOf(node));
}

/** Whether `point` sits at the very start or end of `block`'s content. */
function $atEdge(block: LexicalNode, point: PointType, edge: 'start' | 'end') {
  let node = point.getNode();
  const size = $isTextNode(node)
    ? node.getTextContentSize()
    : $isElementNode(node)
      ? node.getChildrenSize()
      : 1;
  if (point.offset !== (edge === 'start' ? 0 : size)) return false;
  while (!node.is(block)) {
    const sibling =
      edge === 'start' ? node.getPreviousSibling() : node.getNextSibling();
    if (sibling) return false;
    const parent = node.getParent();
    if (!parent) return false;
    node = parent;
  }
  return true;
}

function $selectWithin(block: LexicalNode) {
  if ($isElementNode(block)) {
    block.selectEnd();
    return;
  }
  const selection = $createNodeSelection();
  selection.add(block.getKey());
  $setSelection(selection);
}

/**
 * Show and edit one block of a document inside an editor that holds the
 * whole document: every element outside the block's path is hidden, the
 * selection stays inside the block, and edits that would reach outside it
 * (merging into a neighbour, splitting off a new block, selecting all) stay
 * inside it. Edits go to the document through the editor's own sync.
 */
export function registerSyncedBlockScope(
  editor: LexicalEditor,
  options: SyncedBlockScopeOptions
): () => void {
  let hidden = new Set<HTMLElement>();
  let blockKey: NodeKey | undefined;

  const hideOutside = (blockElement: HTMLElement | null) => {
    const root = editor.getRootElement();
    const next = new Set<HTMLElement>();
    if (root) {
      let child: HTMLElement | null = blockElement;
      while (child && child !== root) {
        const parent: HTMLElement | null = child.parentElement;
        if (!parent) break;
        for (const sibling of parent.children) {
          if (sibling !== child && sibling instanceof HTMLElement) {
            next.add(sibling);
          }
        }
        child = parent;
      }
      if (!blockElement) {
        for (const element of root.children) {
          if (element instanceof HTMLElement) next.add(element);
        }
      }
    }
    for (const element of hidden) {
      if (!next.has(element)) element.style.removeProperty('display');
    }
    for (const element of next) element.style.display = 'none';
    hidden = next;
  };

  const sync = () => {
    const found = editor.read(() => {
      const block = $findBlockById(options.nodeId, options.nodeKeyForId);
      blockKey = block?.getKey();
      if (!block) return undefined;
      const selection = $getSelection();
      const escaped =
        $isRangeSelection(selection) &&
        (!$inBlock(block, selection.anchor.getNode()) ||
          !$inBlock(block, selection.focus.getNode()));
      return {
        key: block.getKey(),
        escaped,
        markdown: $blockAsMarkdown(block),
      };
    });
    if (!found) {
      hideOutside(null);
      options.onChange({ status: 'missing' });
      return;
    }
    hideOutside(editor.getElementByKey(found.key));
    options.onChange({ status: 'ready', markdown: found.markdown });
    const root = editor.getRootElement();
    if (found.escaped && root?.contains(document.activeElement)) {
      editor.update(() => {
        const block = $getNodeByKey(found.key);
        if (block) $selectWithin(block);
      });
    }
  };

  /** The block when the selection is inside it. */
  const $selectedBlock = () => {
    const block = blockKey ? $getNodeByKey(blockKey) : null;
    if (!block) return null;
    const selection = $getSelection();
    if ($isNodeSelection(selection)) {
      return selection.getNodes().every((node) => $inBlock(block, node))
        ? block
        : null;
    }
    if (!$isRangeSelection(selection)) return null;
    return $inBlock(block, selection.anchor.getNode()) &&
      $inBlock(block, selection.focus.getNode())
      ? block
      : null;
  };

  /** Whether deleting from here would reach outside the block. */
  const $deleteLeaves = (backward: boolean) => {
    const block = blockKey ? $getNodeByKey(blockKey) : null;
    if (!block) return true;
    const selection = $getSelection();
    if ($isNodeSelection(selection)) return selection.has(block.getKey());
    if (!$isRangeSelection(selection) || !selection.isCollapsed()) {
      return false;
    }
    if ($isDecoratorNode(block)) return true;
    return $atEdge(block, selection.anchor, backward ? 'start' : 'end');
  };

  const guardDelete = (backward: boolean) => (event: KeyboardEvent | null) => {
    if (!$deleteLeaves(backward)) return false;
    event?.preventDefault();
    return true;
  };

  sync();

  return mergeRegister(
    () => {
      for (const element of hidden) element.style.removeProperty('display');
      hidden = new Set();
    },
    editor.registerUpdateListener(sync),
    editor.registerCommand(
      KEY_BACKSPACE_COMMAND,
      guardDelete(true),
      COMMAND_PRIORITY_CRITICAL
    ),
    editor.registerCommand(
      KEY_DELETE_COMMAND,
      guardDelete(false),
      COMMAND_PRIORITY_CRITICAL
    ),
    ...[DELETE_CHARACTER_COMMAND, DELETE_WORD_COMMAND, DELETE_LINE_COMMAND].map(
      (command) =>
        editor.registerCommand(
          command,
          (backward) => $deleteLeaves(backward),
          COMMAND_PRIORITY_CRITICAL
        )
    ),
    // Enter would split off a new block beside this one, out of view: it
    // breaks the line instead. Inline menus registered earlier still take it.
    editor.registerCommand(
      KEY_ENTER_COMMAND,
      (event) => {
        if (options.isInlineMenuOpen?.() || !$selectedBlock()) return false;
        event?.preventDefault();
        return editor.dispatchCommand(INSERT_LINE_BREAK_COMMAND, false);
      },
      COMMAND_PRIORITY_CRITICAL
    ),
    editor.registerCommand(
      INSERT_PARAGRAPH_COMMAND,
      () => {
        if (!$selectedBlock()) return true;
        return editor.dispatchCommand(INSERT_LINE_BREAK_COMMAND, false);
      },
      COMMAND_PRIORITY_CRITICAL
    ),
    editor.registerCommand(
      SELECT_ALL_COMMAND,
      (event) => {
        const block = blockKey ? $getNodeByKey(blockKey) : null;
        if (!block) return false;
        event?.preventDefault();
        if ($isElementNode(block)) block.select(0, block.getChildrenSize());
        else $selectWithin(block);
        return true;
      },
      COMMAND_PRIORITY_CRITICAL
    ),
    editor.registerCommand(
      PASTE_COMMAND,
      (event) => {
        // Pasted blocks would land beside the block, out of view: paste text
        // into the block instead.
        const selection = $getSelection();
        if (!$isRangeSelection(selection) || !$selectedBlock()) return false;
        const text =
          event instanceof ClipboardEvent
            ? event.clipboardData?.getData('text/plain')
            : undefined;
        if (!text) return false;
        event.preventDefault();
        selection.insertRawText(text);
        return true;
      },
      COMMAND_PRIORITY_CRITICAL
    )
  );
}
