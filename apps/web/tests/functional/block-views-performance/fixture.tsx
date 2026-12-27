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

const BLOCKS = 1000;
const STATUSES = ['Backlog', 'Ready', 'Doing', 'Review', 'Done'];

/** A day of the current month, so the calendar has every block in view. */
function day(index: number) {
  const now = new Date();
  const month = String(now.getMonth() + 1).padStart(2, '0');
  const date = String((index % 28) + 1).padStart(2, '0');
  return `${now.getFullYear()}-${month}-${date}`;
}

// Ten sections of a heading, nine subheadings and ten items under each.
const rows = Array.from({ length: BLOCKS }, (_, i): BlockViewRow => {
  const depth = i % 100 === 0 ? 0 : i % 10 === 0 ? 1 : 2;
  return {
    key: `row-${i}`,
    id: `row-${i}`,
    depth,
    text: `Block ${i} with a line of ordinary text`,
    heading: depth < 2,
    hasChildren: depth < 2,
    tags: [`tag${i % 7}`],
    fields: {
      Status: STATUSES[i % STATUSES.length],
      Hours: String(i % 9),
      Due: day(i),
      End: day(Math.min(27, (i % 28) + 3)),
    },
    fieldTypes: {
      Status: 'text',
      Hours: 'number',
      Due: 'date',
      End: 'date',
    },
  };
});
const graph = indexReferences(
  rows,
  Array.from({ length: BLOCKS / 2 }, (_, i) => ({
    source: `row-${i * 2}`,
    target: `row-${(i * 7 + 1) % BLOCKS}`,
  }))
);

function Fixture() {
  const [config, setConfig] = createSignal<BlockViewConfig>({
    ...defaultBlockViewConfig(),
    layout: 'table',
    group: 'field:Status',
    date: 'Due',
    end: 'End',
  });
  return (
    <BlockReferenceContext.Provider
      value={{
        graph: () => graph,
        edges: () => graph.edges,
        canEdit: () => false,
        show: () => {},
      }}
    >
      <div class="flex h-screen w-screen flex-col" data-testid="view">
        <BlockViews
          rows={rows}
          config={config()}
          onConfig={setConfig}
          onOpen={() => {}}
        />
      </div>
      <output data-testid="layout" class="sr-only">
        {config().layout}
      </output>
    </BlockReferenceContext.Provider>
  );
}

const root = document.getElementById('root');
if (root) render(() => <Fixture />, root);
