import { $createQuoteNode, QuoteNode } from '@lexical/rich-text';
import {
  $getId,
  type NodeIdMappings,
  nodeIdPlugin,
} from '@rox-one/lexical-core/plugins/nodeIdPlugin';
import {
  $createParagraphNode,
  $createTextNode,
  $getRoot,
  createEditor,
  ParagraphNode,
} from 'lexical';
import { err, ok } from 'neverthrow';
import { describe, expect, it, vi } from 'vitest';
import { $selectionStartObject } from './block-object-commands';
import {
  $quoteMarkdown,
  type QuoteCardServices,
  quoteCardTitle,
  saveQuoteCard,
} from './quote-card';

function services() {
  return {
    registerBlock: vi
      .fn<QuoteCardServices['registerBlock']>()
      .mockResolvedValue(ok({ objectId: 'object-1' })),
    createDocument: vi
      .fn<QuoteCardServices['createDocument']>()
      .mockResolvedValue('card-1'),
    captureRecord: vi
      .fn<QuoteCardServices['captureRecord']>()
      .mockResolvedValue(ok({})),
    deleteDocument: vi
      .fn<QuoteCardServices['deleteDocument']>()
      .mockResolvedValue(ok({})),
    refreshLibrary: vi.fn<QuoteCardServices['refreshLibrary']>(),
  };
}

const SOURCE = {
  documentId: 'source-doc',
  block: { nodeId: 'block1', kind: 'paragraph' as const },
  text: 'Quoted sentence.',
  markdown: '> Quoted sentence.',
};

describe('saveQuoteCard', () => {
  it('captures a document of its own that links to the quoted block', async () => {
    const api = services();
    expect(await saveQuoteCard(SOURCE, api)).toBe('card-1');
    expect(api.captureRecord).toHaveBeenCalledWith(
      expect.objectContaining({
        documentId: 'card-1',
        content: 'Quoted sentence.',
        sourceObjectId: 'object-1',
      })
    );
    expect(api.deleteDocument).not.toHaveBeenCalled();
  });

  it('creates nothing when the block cannot be registered', async () => {
    const api = services();
    api.registerBlock.mockResolvedValue(err('NOT_FOUND'));
    expect(await saveQuoteCard(SOURCE, api)).toBeUndefined();
    expect(api.createDocument).not.toHaveBeenCalled();
  });

  it('removes the document when it cannot be captured', async () => {
    const api = services();
    api.captureRecord.mockResolvedValue(err('SERVER_ERROR'));
    expect(await saveQuoteCard(SOURCE, api)).toBeUndefined();
    expect(api.deleteDocument).toHaveBeenCalledWith({ documentId: 'card-1' });
  });
});

describe('quote card content', () => {
  function editorWith(fill: () => void) {
    const editor = createEditor({ nodes: [QuoteNode] });
    const mappings: NodeIdMappings = {
      idToNodeKeyMap: new Map(),
      nodeKeyToIdMap: new Map(),
    };
    nodeIdPlugin({ nodes: [ParagraphNode, QuoteNode], mappings })(editor);
    editor.update(fill, { discrete: true });
    return editor;
  }

  it('quotes every line and escapes markdown, leaving the document alone', () => {
    const editor = editorWith(() =>
      $getRoot().append($createParagraphNode().append($createTextNode('kept')))
    );
    let markdown = '';
    editor.update(
      () => {
        markdown = $quoteMarkdown('a *literal* star\n\nsecond line');
      },
      { discrete: true }
    );
    expect(markdown).toBe('> a \\*literal\\* star\n> second line');
    expect(
      editor.getEditorState().read(() => $getRoot().getTextContent())
    ).toBe('kept');
  });

  it('names the block the selection starts in, whichever way it was made', () => {
    const editor = editorWith(() =>
      $getRoot().append(
        $createParagraphNode().append($createTextNode('first')),
        $createQuoteNode().append($createTextNode('second'))
      )
    );
    editor.update(
      () => {
        const [first, second] = $getRoot().getChildren<ParagraphNode>();
        const id = $getId(first);
        expect(id).toBeTruthy();
        const selection = first.select(0, 0);
        selection.focus.set(second.getKey(), 1, 'element');
        expect($selectionStartObject()).toEqual({
          nodeId: id,
          kind: 'paragraph',
        });
        selection.anchor.set(second.getKey(), 1, 'element');
        selection.focus.set(first.getKey(), 0, 'element');
        expect($selectionStartObject()).toEqual({
          nodeId: id,
          kind: 'paragraph',
        });
      },
      { discrete: true }
    );
  });

  it('shortens a long quote for the card name', () => {
    expect(quoteCardTitle(' two\n lines ')).toBe('two lines');
    expect(quoteCardTitle('x'.repeat(200))).toBe(`${'x'.repeat(70)}…`);
  });
});
