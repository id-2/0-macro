import { describeDocumentProviderContract } from '@app/lib/extension-host/tests/document-provider-contract';
import {
  getExtensionUiKit,
  registerExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { screen, waitFor } from '@solidjs/testing-library';
import { Button } from '@ui';
import {
  $createParagraphNode,
  $createTextNode,
  $getRoot,
  getNearestEditorFromDOMNode,
  type LexicalEditor,
} from 'lexical';
import { afterEach, beforeEach, vi } from 'vitest';

vi.mock('@core/component/LexicalMarkdown/component/menu/MentionsMenu', () => ({
  MentionsMenu: () => null,
}));
vi.mock('@core/component/LexicalMarkdown/component/menu/EmojiMenu', () => ({
  EmojiMenu: () => null,
}));
vi.mock('@core/component/LexicalMarkdown/component/menu/SnippetsMenu', () => ({
  SnippetsMenu: () => null,
}));

/** Reports each observed element once, which is how the editor learns it is mounted. */
class ResizeObserverStub {
  constructor(private readonly callback: ResizeObserverCallback) {}
  observe() {
    queueMicrotask(() => this.callback([], this));
  }
  unobserve() {}
  disconnect() {}
}
class ObserverStub {
  observe() {}
  unobserve() {}
  disconnect() {}
}

beforeEach(() => {
  // The app registers its components at startup; the toolbar needs the button.
  registerExtensionUiKit({ ...getExtensionUiKit(), Button });
  Element.prototype.scrollIntoView = vi.fn();
  // jsdom lays nothing out; Lexical measures the caret to keep it in view.
  Range.prototype.getBoundingClientRect = () => new DOMRect();
  vi.stubGlobal('ResizeObserver', ResizeObserverStub);
  vi.stubGlobal('IntersectionObserver', ObserverStub);
  vi.stubGlobal('scrollTo', vi.fn() as unknown as typeof window.scrollTo);
});
afterEach(() => {
  vi.unstubAllGlobals();
});

/** The app's Markdown editor the provider mounted for `name`. */
async function editorOf(name: string): Promise<LexicalEditor> {
  const field = await screen.findByLabelText(name);
  return waitFor(() => {
    const editor = getNearestEditorFromDOMNode(field);
    if (!editor) throw new Error('editor not mounted');
    return editor;
  });
}

let edits = 0;

/** Parts the editor holds in its own format or not at all; saving must keep them as written. */
const TEXT = `---
title: Report
tags: [a, b]
---

# Notes

| a | b |
| --- | --- |
| 1 | 2 |

See [the plan](./plan.markdown).

First line.
`;

describeDocumentProviderContract({
  packageId: 'rox.markdown',
  fixture: { fileType: 'markdown', text: TEXT },
  opened: async (name) => {
    await screen.findByText('First line.');
    await editorOf(name);
  },
  // A paragraph typed at the end, through the editor's own update path.
  edit: async (name) => {
    const editor = await editorOf(name);
    edits += 1;
    editor.update(() => {
      $getRoot().append(
        $createParagraphNode().append($createTextNode(`Edit ${edits}`))
      );
    });
    await screen.findByText(`Edit ${edits}`);
  },
  edited: `${TEXT}\nEdit `,
});
