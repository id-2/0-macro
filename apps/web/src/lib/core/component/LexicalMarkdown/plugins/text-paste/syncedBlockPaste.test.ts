import { $isSyncedBlockNode, SyncedBlockNode } from '@rox-one/lexical-core';
import {
  $createParagraphNode,
  $getRoot,
  $insertNodes,
  createEditor,
  type LexicalNode,
  PASTE_COMMAND,
} from 'lexical';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { textPastePlugin } from './textPastePlugin';

const flags = vi.hoisted(() => ({ ENABLE_NEW_DOCUMENT_BLOCKS: false }));

// Keep the paste tests independent of application boot and editor UI wiring.
vi.mock('@core/constant/featureFlags', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  get ENABLE_NEW_DOCUMENT_BLOCKS() {
    return flags.ENABLE_NEW_DOCUMENT_BLOCKS;
  },
}));
vi.mock('@core/internal/BlockLoader', () => ({}));
vi.mock('../../utils', () => ({
  $insertNodesAndSplitList: (nodes: LexicalNode[]) => $insertNodes(nodes),
}));
vi.mock('../mentions', () => ({}));
vi.mock('@queries/storage/pr-mention', () => ({}));

const BLOCK_URL =
  'https://dev.rox.one/app/block/019507e8-14a3-7bc1-8610-419f16bd03a8';

class TestClipboardEvent extends Event {
  clipboardData = {
    getData: (type: string) => (type === 'text/plain' ? BLOCK_URL : ''),
  } as DataTransfer;
}

/** Pastes a block's permanent link and says whether it became an embed. */
function pastedAsSyncedBlock(): boolean {
  const editor = createEditor({
    nodes: [SyncedBlockNode],
    onError: (error) => {
      throw error;
    },
  });
  editor.update(
    () => {
      const paragraph = $createParagraphNode();
      $getRoot().append(paragraph);
      paragraph.select();
    },
    { discrete: true }
  );
  const unregister = textPastePlugin()(editor);
  editor.update(
    () => {
      editor.dispatchCommand(
        PASTE_COMMAND,
        new TestClipboardEvent('paste') as ClipboardEvent
      );
    },
    { discrete: true }
  );
  unregister();
  return editor
    .getEditorState()
    .read(() => $getRoot().getChildren().some($isSyncedBlockNode));
}

beforeEach(() => {
  vi.stubGlobal('ClipboardEvent', TestClipboardEvent);
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('pasting a block link', () => {
  it('embeds the block once every open tab can read synced blocks', () => {
    flags.ENABLE_NEW_DOCUMENT_BLOCKS = true;
    expect(pastedAsSyncedBlock()).toBe(true);
  });

  it('leaves the link alone while an older tab would delete the embed', () => {
    flags.ENABLE_NEW_DOCUMENT_BLOCKS = false;
    expect(pastedAsSyncedBlock()).toBe(false);
  });
});
