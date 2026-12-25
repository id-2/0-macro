import '../../../src/index.css';
import { BlockReferenceContext } from '@app/features/block-md/component/BlockReferences';
import { BlockViewEmbed } from '@app/features/block-md/component/BlockViewEmbed';
import {
  type BlockViewConfig,
  type BlockViewRow,
  BlockViews,
  defaultBlockViewConfig,
} from '@app/features/block-md/component/BlockViews';
import { BlockWorkspace } from '@app/features/block-md/component/BlockWorkspace';
import {
  $readWorkspace,
  editBlockData,
} from '@app/features/block-md/component/block-data';
import { $readBlockOutline } from '@app/features/block-md/component/block-outline';
import { indexReferences } from '@app/features/block-md/component/block-references';
import { $setId } from '@rox-one/lexical-core/plugins/nodeIdPlugin';
import { QueryClient, QueryClientProvider } from '@tanstack/solid-query';
import {
  $createParagraphNode,
  $createTextNode,
  $getRoot,
  createEditor,
} from 'lexical';
import { createSignal, onCleanup } from 'solid-js';
import { render } from 'solid-js/web';

function row(
  index: number,
  text: string,
  fields: Record<string, string>
): BlockViewRow {
  return {
    key: `row-${index}`,
    id: `row-${index}`,
    depth: 0,
    text,
    heading: false,
    hasChildren: false,
    tags: [],
    fields,
    fieldTypes: { Name: 'text', Code: 'text', Hours: 'number' },
  };
}

// Every block has its own value on both axes: the pivot's worst case.
const rows = Array.from({ length: 400 }, (_, i) =>
  row(i, `Block ${i}`, { Name: `Name ${i}`, Code: `Code ${i}`, Hours: '2' })
);
const graph = indexReferences(rows, [
  { source: 'row-0', target: 'row-1' },
  { source: 'row-0', target: 'row-2' },
  { source: 'row-2', target: 'row-3' },
]);

function Fixture() {
  const [config, setConfig] = createSignal<BlockViewConfig>({
    ...defaultBlockViewConfig(),
    layout: 'pivot',
    group: 'field:Name',
    columns: 'calc:Double',
    rules: {
      match: 'all',
      formulas: [{ name: 'Double', expression: '{Hours} * 2' }],
      conditions: [],
    },
  });
  const [opened, setOpened] = createSignal('');
  return (
    <BlockReferenceContext.Provider
      value={{
        graph: () => graph,
        edges: () => graph.edges,
        canEdit: () => false,
        show: () => {},
      }}
    >
      <div class="flex h-screen w-screen flex-col">
        <BlockViews
          rows={rows}
          config={config()}
          onConfig={setConfig}
          onOpen={(block) => setOpened(block.text)}
        />
        <output data-testid="opened">{opened()}</output>
        <output data-testid="config">{JSON.stringify(config())}</output>
      </div>
    </BlockReferenceContext.Provider>
  );
}

const placed = (index: number, text: string, value: string): BlockViewRow => ({
  ...row(index, text, { Where: value }),
  fieldTypes: { Where: 'location' },
});
const places = [
  placed(0, 'Tower', '48.8584, 2.2945'),
  placed(1, 'Louvre', '48.8606, 2.3376'),
  placed(2, 'Cathedral', '48.853, 2.3499'),
  placed(3, 'Kremlin', '55.752, 37.6175'),
  placed(4, 'Kremlin tour', '55.752, 37.6175'),
  placed(5, 'Undecided', ''),
];

function PlacesOnMap() {
  const [config, setConfig] = createSignal<BlockViewConfig>({
    ...defaultBlockViewConfig(),
    layout: 'map',
  });
  const [opened, setOpened] = createSignal('');
  return (
    <div class="flex h-screen w-screen flex-col">
      <BlockViews
        rows={places}
        config={config()}
        onConfig={setConfig}
        onOpen={(block) => setOpened(block.text)}
      />
      <output data-testid="opened">{opened()}</output>
    </div>
  );
}

/** A document whose saved view a link names, beside an embed of that view. */
function SavedView() {
  const editor = createEditor();
  editor.setRootElement(document.createElement('div'));
  editor.update(
    () => {
      for (const text of ['Buy milk', 'Call the bank', 'Buy bread'])
        $getRoot().append($createParagraphNode().append($createTextNode(text)));
    },
    { discrete: true }
  );
  const views = (query: string) => [
    {
      name: 'Shopping',
      config: {
        ...defaultBlockViewConfig(),
        layout: 'gallery',
        query,
      } as const,
    },
  ];
  const save = (query: string) => {
    const before = editor.read($readWorkspace);
    if (before)
      editBlockData(editor, () => true, {
        kind: 'workspace',
        before,
        value: { ...before, views: views(query) },
      });
  };
  save('buy');
  const [rows, setRows] = createSignal(editor.read($readBlockOutline));
  onCleanup(
    editor.registerUpdateListener(({ editorState }) => {
      setRows(editorState.read($readBlockOutline));
    })
  );
  const [requested, setRequested] = createSignal({ name: 'Shopping' });
  return (
    <QueryClientProvider client={new QueryClient()}>
      <button type="button" onClick={() => save('call')}>
        Save another search
      </button>
      <button type="button" onClick={() => setRequested({ name: 'Gone' })}>
        Follow an old link
      </button>
      <div class="flex h-96 w-screen flex-col" data-testid="panel">
        <BlockWorkspace
          editor={editor}
          rows={rows()}
          onOpen={() => {}}
          documentId="doc"
          allowLinks
          canEdit
          ready
          requestedView={requested()}
        >
          <p>Outline</p>
        </BlockWorkspace>
      </div>
      <div class="flex h-96 w-screen flex-col" data-testid="embed">
        <BlockViewEmbed editor={editor} documentId="doc" name="Shopping" />
      </div>
    </QueryClientProvider>
  );
}

/** A project beside one of its expenses; others are in another document. */
function ProjectExpenses() {
  const editor = createEditor();
  editor.setRootElement(document.createElement('div'));
  editor.update(
    () => {
      for (const text of ['Launch', 'Venue']) {
        const block = $createParagraphNode().append($createTextNode(text));
        $setId(block, text.toLowerCase());
        $getRoot().append(block);
      }
    },
    { discrete: true }
  );
  const [rows, setRows] = createSignal(editor.read($readBlockOutline));
  onCleanup(
    editor.registerUpdateListener(({ editorState }) => {
      setRows(editorState.read($readBlockOutline));
    })
  );
  return (
    <QueryClientProvider client={new QueryClient()}>
      <div class="flex h-screen w-screen flex-col">
        <BlockWorkspace
          editor={editor}
          rows={rows()}
          onOpen={() => {}}
          documentId="doc"
          allowLinks
          canEdit
          ready
        >
          <p>Outline</p>
        </BlockWorkspace>
      </div>
    </QueryClientProvider>
  );
}

const root = document.getElementById('root');
const search = new URLSearchParams(location.search);
if (root)
  render(() => {
    if (search.has('saved')) return <SavedView />;
    if (search.has('map')) return <PlacesOnMap />;
    if (search.has('rollup')) return <ProjectExpenses />;
    return <Fixture />;
  }, root);
