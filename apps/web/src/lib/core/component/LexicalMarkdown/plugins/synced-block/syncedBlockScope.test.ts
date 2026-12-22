import { registerRichText } from '@lexical/rich-text';
import { SupportedNodeTypes } from '@rox-one/lexical-core';
import { $getId, $setId } from '@rox-one/lexical-core/plugins/nodeIdPlugin';
import {
  $createParagraphNode,
  $createTextNode,
  $getRoot,
  $isParagraphNode,
  $isTextNode,
  createEditor,
  DELETE_CHARACTER_COMMAND,
  DELETE_LINE_COMMAND,
  DELETE_WORD_COMMAND,
  INSERT_PARAGRAPH_COMMAND,
  KEY_ENTER_COMMAND,
  type LexicalEditor,
} from 'lexical';
import { afterEach, describe, expect, it } from 'vitest';
import {
  registerSyncedBlockScope,
  type SyncedBlockScopeState,
} from './syncedBlockScope';

const cleanups: Array<() => void> = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
  document.body.innerHTML = '';
});

function setup() {
  const editor = createEditor({
    nodes: [...SupportedNodeTypes],
    onError: (error) => {
      throw error;
    },
  });
  const root = document.createElement('div');
  root.contentEditable = 'true';
  document.body.append(root);
  editor.setRootElement(root);
  cleanups.push(registerRichText(editor));
  editor.update(
    () => {
      for (const id of ['before', 'shared', 'after']) {
        const paragraph = $createParagraphNode();
        paragraph.append($createTextNode(`${id} text`));
        $setId(paragraph, id);
        $getRoot().append(paragraph);
      }
    },
    { discrete: true }
  );
  const states: SyncedBlockScopeState[] = [];
  cleanups.push(
    registerSyncedBlockScope(editor, {
      nodeId: 'shared',
      onChange: (state) => states.push(state),
    })
  );
  return { editor, root, states };
}

function paragraphs(editor: LexicalEditor) {
  return editor.read(() =>
    $getRoot()
      .getChildren()
      .filter($isParagraphNode)
      .map((node) => ({ id: $getId(node), text: node.getTextContent() }))
  );
}

function selectShared(editor: LexicalEditor, offset: number) {
  editor.update(
    () => {
      const shared = $getRoot().getChildAtIndex(1);
      const text = $isParagraphNode(shared) ? shared.getFirstChild() : null;
      if ($isTextNode(text)) text.select(offset, offset);
    },
    { discrete: true }
  );
}

describe('registerSyncedBlockScope', () => {
  it('shows only the source block and reports its Markdown', () => {
    const { root, states } = setup();

    const [before, shared, after] = Array.from(root.children) as HTMLElement[];
    expect(before!.style.display).toBe('none');
    expect(shared!.style.display).toBe('');
    expect(after!.style.display).toBe('none');
    expect(states.at(-1)).toEqual({ status: 'ready', markdown: 'shared text' });
  });

  it('keeps Enter inside the block instead of adding a new block', () => {
    const { editor } = setup();
    selectShared(editor, 3);

    editor.update(
      () => {
        editor.dispatchCommand(INSERT_PARAGRAPH_COMMAND, undefined);
      },
      { discrete: true }
    );

    expect(paragraphs(editor).map(({ id }) => id)).toEqual([
      'before',
      'shared',
      'after',
    ]);
  });

  it('keeps the Enter key inside the block at its start', () => {
    const { editor } = setup();
    selectShared(editor, 0);

    editor.update(
      () => {
        editor.dispatchCommand(
          KEY_ENTER_COMMAND,
          new KeyboardEvent('keydown', { key: 'Enter' })
        );
      },
      { discrete: true }
    );

    expect(paragraphs(editor).map(({ id }) => id)).toEqual([
      'before',
      'shared',
      'after',
    ]);
  });

  it.each([DELETE_CHARACTER_COMMAND, DELETE_WORD_COMMAND, DELETE_LINE_COMMAND])(
    'does not merge the block into a hidden neighbour (%#)',
    (command) => {
      const { editor } = setup();
      selectShared(editor, 0);

      editor.update(
        () => {
          editor.dispatchCommand(command, true);
        },
        { discrete: true }
      );

      expect(paragraphs(editor)).toEqual([
        { id: 'before', text: 'before text' },
        { id: 'shared', text: 'shared text' },
        { id: 'after', text: 'after text' },
      ]);
    }
  );

  it('reports a deleted source block as missing and restores the view on cleanup', () => {
    const { editor, root, states } = setup();

    editor.update(
      () => {
        $getRoot().getChildAtIndex(1)?.remove();
      },
      { discrete: true }
    );

    expect(states.at(-1)).toEqual({ status: 'missing' });
    cleanups.splice(0).forEach((cleanup) => cleanup());
    for (const element of Array.from(root.children) as HTMLElement[]) {
      expect(element.style.display).toBe('');
    }
  });
});
