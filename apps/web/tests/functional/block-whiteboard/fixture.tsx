import '../../../src/index.css';
import { BlockWhiteboard } from '@app/features/block-md/component/BlockWhiteboard';
import {
  $projectRow,
  $readProperties,
  editBlockData,
} from '@app/features/block-md/component/block-data';
import { $readBlockOutline } from '@app/features/block-md/component/block-outline';
import {
  $changeBoardElements,
  $readBoardElements,
} from '@app/features/block-md/component/board-elements';
import type { BoardHost } from '@app/features/block-md/primitives/create-board-editor';
import {
  $setId,
  nodeIdPlugin,
} from '@rox-one/lexical-core/plugins/nodeIdPlugin';
import {
  $createParagraphNode,
  $createTextNode,
  $getRoot,
  createEditor,
  ParagraphNode,
} from 'lexical';
import { createSignal } from 'solid-js';
import { render } from 'solid-js/web';

// The saved document stands in for the synced one across reloads.
const STORAGE = 'block-whiteboard-fixture';
const IMAGE =
  'data:image/svg+xml,' +
  encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" width="400" height="200"><rect width="400" height="200" fill="teal"/></svg>'
  );

const editor = createEditor({
  nodes: [ParagraphNode],
  onError: (error) => {
    throw error;
  },
});
nodeIdPlugin({
  nodes: [ParagraphNode],
  mappings: { idToNodeKeyMap: new Map(), nodeKeyToIdMap: new Map() },
})(editor);
editor.setRootElement(document.createElement('div'));
const saved = sessionStorage.getItem(STORAGE);
if (saved) editor.setEditorState(editor.parseEditorState(saved));
else
  editor.update(
    () => {
      for (const name of ['Alpha', 'Beta', 'Gamma']) {
        const node = $createParagraphNode().append($createTextNode(name));
        $getRoot().append(node);
        $setId(node, name);
      }
    },
    { discrete: true }
  );

function BlockWhiteboardFixture() {
  const canEdit = !new URLSearchParams(location.search).has('reader');
  const read = () =>
    editor.getEditorState().read(() => ({
      rows: $readBlockOutline().map($projectRow),
      elements: $readBoardElements(),
    }));
  const [state, setState] = createSignal(read());
  const [opened, setOpened] = createSignal('');
  const apply = (change: Parameters<typeof editBlockData>[2]) => {
    const ok = editBlockData(editor, () => canEdit, change);
    sessionStorage.setItem(
      STORAGE,
      JSON.stringify(editor.getEditorState().toJSON())
    );
    setState(read());
    return ok;
  };
  // Someone else edits the document and renames every section.
  window.addEventListener('fixture:remote-edit', () => {
    editor.update(
      () => {
        $getRoot().append($createParagraphNode());
        $changeBoardElements(
          $readBoardElements().flatMap((before) =>
            before.kind === 'section'
              ? [{ before, value: { ...before, title: 'Theirs' } }]
              : []
          )
        );
      },
      { discrete: true }
    );
    setState(read());
  });
  const board: BoardHost = {
    elements: () => state().elements,
    change: apply,
    open: (element) => setOpened(element.documentId),
    files: {
      upload: async () => 'uploaded',
      imageUrl: async () => IMAGE,
      DocumentName: () => <>Roadmap canvas</>,
      Picker: (props) => (
        <div>
          <button
            type="button"
            onClick={() =>
              props.onSelect({
                id: 'nested-1',
                name: 'Roadmap canvas',
                fileType: props.mode === 'image' ? 'png' : 'canvas',
              })
            }
          >
            Roadmap canvas
          </button>
          {props.children}
        </div>
      ),
    },
  };
  return (
    <main class="flex h-dvh flex-col bg-panel text-ink">
      <BlockWhiteboard
        rows={state().rows}
        visible={state().rows}
        onOpen={() => {}}
        // Saves a property the way the properties form does.
        onEdit={
          canEdit
            ? (row) => {
                const before = editor
                  .getEditorState()
                  .read(() => $readProperties(row));
                if (before)
                  apply({
                    kind: 'properties',
                    row,
                    before,
                    value: {
                      ...before,
                      fields: [
                        { name: 'Status', type: 'text', value: 'Reviewed' },
                      ],
                    },
                  });
              }
            : undefined
        }
        onMove={
          canEdit
            ? (row, value) => apply({ kind: 'move', row, value })
            : undefined
        }
        board={board}
      />
      <output data-testid="opened" class="text-xs">
        {opened()}
      </output>
    </main>
  );
}

const root = document.getElementById('root');
if (!root) throw new Error('Missing fixture root');
render(() => <BlockWhiteboardFixture />, root);
