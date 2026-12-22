import { createHeadlessEditor } from '@lexical/headless';
import { $isListItemNode } from '@lexical/list';
import { $convertToMarkdownString } from '@lexical/markdown';
import { $dfs } from '@lexical/utils';
import { $getRoot } from 'lexical';
import { afterEach, describe, expect, it } from 'vitest';
import { NodeReplacements, SupportedNodeTypes } from '../node-list';
import { setSyncedBlockContent } from '../nodes/SyncedBlockNode';
import { EXTERNAL_TRANSFORMERS } from '../transformers';
import { $blockAsMarkdown } from '../utils/block-markdown';
import {
  markdownToSerializedEditorStateWithIds,
  serializedEditorStateToMarkdown,
} from '../utils/markdown-state';
import { markdownToPlainText } from '../utils/parsers';

const objectId = '0193f3a2-7c1e-7b4e-9a1d-2f6c8e4b5a10';
const markdown = `<m-synced-block>${JSON.stringify({ objectId })}</m-synced-block>`;

function exportExternally(source: string) {
  const editor = createHeadlessEditor({
    nodes: [...SupportedNodeTypes, ...NodeReplacements],
  });
  const state = editor.parseEditorState(
    markdownToSerializedEditorStateWithIds(source)
  );
  return state.read(() => $convertToMarkdownString(EXTERNAL_TRANSFORMERS));
}

const reader = {};
afterEach(() => setSyncedBlockContent(objectId, reader, undefined));

function blockMarkdown(source: string, pick: 'first' | 'second-item') {
  const editor = createHeadlessEditor({
    nodes: [...SupportedNodeTypes, ...NodeReplacements],
  });
  const state = editor.parseEditorState(
    markdownToSerializedEditorStateWithIds(source)
  );
  return state.read(() => {
    const node =
      pick === 'first'
        ? $getRoot().getFirstChildOrThrow()
        : $dfs()
            .map(({ node }) => node)
            .filter($isListItemNode)[1]!;
    return $blockAsMarkdown(node);
  });
}

describe('$blockAsMarkdown', () => {
  it('exports one block and nothing else of the document', () => {
    expect(blockMarkdown('## Plan\n\nOther text', 'first')).toBe('## Plan');
  });

  it('keeps a list item in its list without its siblings', () => {
    expect(blockMarkdown('- one\n- two\n- three', 'second-item')).toBe('- two');
  });
});

describe('SyncedBlockNode', () => {
  it('stores only the embedded object id and round-trips it', () => {
    const state = markdownToSerializedEditorStateWithIds(markdown);

    expect(state.root.children).toHaveLength(1);
    const [node] = state.root.children;
    expect(node).toMatchObject({ type: 'synced-block', objectId });
    expect(Object.keys(node!)).not.toContain('text');
    expect(serializedEditorStateToMarkdown(state)).toBe(markdown);
  });

  it('keeps the host text free of the source content', () => {
    setSyncedBlockContent(objectId, reader, 'Secret source paragraph');

    expect(markdownToPlainText(markdown)).not.toContain('Secret');
  });

  it('turns a malformed object id into an unknown reference', () => {
    const state = markdownToSerializedEditorStateWithIds(
      '<m-synced-block>{"objectId":"../documents/1"}</m-synced-block>'
    );

    expect(JSON.stringify(state)).not.toContain('synced-block');
  });

  it('exports a placeholder naming only the object when nothing was read', () => {
    expect(exportExternally(markdown)).toBe(
      `> Synced block unavailable (${objectId})`
    );
  });

  it('exports the source content the viewer has read', () => {
    setSyncedBlockContent(objectId, reader, 'Shared paragraph');

    expect(exportExternally(`Before\n\n${markdown}\n\nAfter`)).toBe(
      'Before\n\nShared paragraph\n\nAfter'
    );
  });

  it('keeps exporting while another embed of the object still reads it', () => {
    const other = {};
    setSyncedBlockContent(objectId, reader, 'Shared paragraph');
    setSyncedBlockContent(objectId, other, 'Shared paragraph');
    setSyncedBlockContent(objectId, other, undefined);

    expect(exportExternally(markdown)).toBe('Shared paragraph');
  });
});
