import '../../../src/index.css';
import { BlockReferenceContext } from '@app/features/block-md/component/BlockReferences';
import {
  type BlockViewConfig,
  type BlockViewRow,
  BlockViews,
  defaultBlockViewConfig,
} from '@app/features/block-md/component/BlockViews';
import { indexReferences } from '@app/features/block-md/component/block-references';
import { createSignal } from 'solid-js';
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

const root = document.getElementById('root');
if (root) render(() => <Fixture />, root);
