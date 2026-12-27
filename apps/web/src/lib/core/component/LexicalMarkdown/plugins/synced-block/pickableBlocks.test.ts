import { createHeadlessEditor } from '@lexical/headless';
import {
  NodeReplacements,
  SupportedNodeTypes,
} from '@rox-one/lexical-core/node-list';
import { markdownToSerializedEditorStateWithIds } from '@rox-one/lexical-core/utils/markdown-state';
import { describe, expect, it } from 'vitest';
import { $pickableBlocks } from './pickableBlocks';

function pick(markdown: string, query?: string) {
  const editor = createHeadlessEditor({
    nodes: [...SupportedNodeTypes, ...NodeReplacements],
  });
  return editor
    .parseEditorState(markdownToSerializedEditorStateWithIds(markdown))
    .read(() =>
      $pickableBlocks(query).map(({ kind, text }) => ({ kind, text }))
    );
}

const embed = `<m-synced-block>{"objectId":"0193f3a2-7c1e-7b4e-9a1d-2f6c8e4b5a10"}</m-synced-block>`;

describe('$pickableBlocks', () => {
  it('lists headings, paragraphs, quotes and list items with their kind', () => {
    expect(
      pick(
        `# Plan\n\nShip it\n\n> Said once\n\n- one\n- two\n\n- [ ] check\n\n${embed}`
      )
    ).toEqual([
      { kind: 'heading', text: 'Plan' },
      { kind: 'paragraph', text: 'Ship it' },
      { kind: 'quote', text: 'Said once' },
      { kind: 'list_item', text: 'one' },
      { kind: 'list_item', text: 'two' },
      { kind: 'task', text: 'check' },
    ]);
  });

  it('keeps the blocks whose text contains the query, ignoring case', () => {
    expect(
      pick('Budget for Q1\n\nHiring plan\n\nbudget review', 'BUDGET')
    ).toEqual([
      { kind: 'paragraph', text: 'Budget for Q1' },
      { kind: 'paragraph', text: 'budget review' },
    ]);
  });
});
