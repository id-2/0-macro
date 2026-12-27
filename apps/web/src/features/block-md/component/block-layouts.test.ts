import {
  $createParagraphNode,
  $createTextNode,
  $getRoot,
  createEditor,
} from 'lexical';
import { describe, expect, it } from 'vitest';
import {
  $readWorkspace,
  editBlockData,
  validateBlockData,
  validateWorkspace,
  type Workspace,
} from './block-data';
import {
  GRAPH_NODE_HEIGHT,
  GRAPH_NODE_WIDTH,
  graphLayout,
  graphOf,
  graphSegments,
} from './block-graph';
import {
  calendarMonth,
  dayNumber,
  fieldsOfType,
  kanbanField,
  outlineLanes,
  outlineTree,
  timelineBars,
  viewDateField,
} from './block-layouts';
import { pivotPage, pivotTable } from './block-pivot';
import {
  groupPins,
  parsePlace,
  placeBounds,
  placedRows,
  viewPlaceField,
} from './block-places';
import {
  BLOCK_LAYOUTS,
  type BlockViewConfig,
  type BlockViewRow,
  defaultBlockViewConfig,
  projectBlocks,
} from './block-views';

function row(
  key: string,
  fields: Record<string, string> = {},
  types: Record<string, 'text' | 'date' | 'number'> = {}
): BlockViewRow {
  return {
    key,
    id: key,
    depth: 0,
    text: `Block ${key}`,
    heading: false,
    hasChildren: false,
    tags: [],
    fields,
    fieldTypes: types,
  };
}

describe('layout registry', () => {
  it('keeps the ids saved views already store', () => {
    expect(BLOCK_LAYOUTS).toEqual(
      expect.arrayContaining(['table', 'gallery', 'board'])
    );
    expect(new Set(BLOCK_LAYOUTS).size).toBe(BLOCK_LAYOUTS.length);
  });

  it('reads views saved before the new layouts unchanged', () => {
    const before: Workspace = {
      views: (['table', 'gallery', 'board'] as const).map((layout) => ({
        name: layout,
        config: {
          layout,
          query: 'release',
          tag: 'todo',
          group: 'field:Status',
          sort: 'field:Due',
          descending: true,
        },
      })),
      templates: [],
    };
    expect(validateWorkspace(before)).toEqual(before);
  });

  it('keeps a view saved by a newer version while saving another', () => {
    const editor = createEditor();
    editor.update(
      () => {
        $getRoot().append(
          $createParagraphNode().append($createTextNode('Block'))
        );
      },
      { discrete: true }
    );
    const snapshot = editor.getEditorState().toJSON();
    const key = (name: string) =>
      'blockView-' + encodeURIComponent(JSON.stringify(name));
    const table = { name: 'Table', config: defaultBlockViewConfig() };
    // Stored key order differs from the schema's; the record stays as is.
    const newer = { config: { zoom: 3, layout: 'globe' }, name: 'Globe' };
    snapshot.root.$ = {
      [key('Table')]: JSON.stringify([0, table]),
      [key('Globe')]: JSON.stringify([1, newer]),
    };
    editor.setEditorState(editor.parseEditorState(snapshot));
    const before = editor.getEditorState().read($readWorkspace);
    expect(before).toEqual({ views: [table], later: [newer], templates: [] });
    expect(JSON.stringify(before?.later)).toBe(JSON.stringify([newer]));
    if (!before) return;
    const value: Workspace = {
      ...before,
      views: [
        ...before.views,
        {
          name: 'Board',
          config: { ...defaultBlockViewConfig(), layout: 'kanban' },
        },
      ],
    };
    expect(
      validateWorkspace({
        ...value,
        views: [...value.views, { ...table, name: 'Globe' }],
      })
    ).toBeUndefined();
    expect(
      editBlockData(editor, () => true, { kind: 'workspace', before, value })
    ).toBe(true);
    expect(editor.getEditorState().read($readWorkspace)?.later).toEqual([
      newer,
    ]);
  });

  it('saves a calendar and a timeline with their date properties', () => {
    const value: Workspace = {
      views: [
        {
          name: 'Plan',
          config: {
            ...defaultBlockViewConfig(),
            layout: 'timeline',
            date: 'Start',
            end: 'Due',
          },
        },
      ],
      templates: [],
    };
    expect(validateWorkspace(value)).toEqual(value);
    const unknown = JSON.parse(
      JSON.stringify(value).replace('"timeline"', '"spiral"')
    );
    expect(validateWorkspace(unknown)).toBeUndefined();
  });
});

describe('date layouts', () => {
  it('reads only real calendar dates', () => {
    expect(dayNumber('1970-01-02')).toBe(1);
    expect(dayNumber('2026-02-30')).toBeUndefined();
    expect(dayNumber('2026-2-3')).toBeUndefined();
    expect(dayNumber(undefined)).toBeUndefined();
  });

  it('uses the saved date property, else the first one blocks have', () => {
    const rows = [
      row('a', { Note: 'x' }, { Note: 'text' }),
      row('b', { Due: '2026-01-01' }, { Due: 'date' }),
      row('c', { Start: '2026-01-01' }, { Start: 'date' }),
    ];
    const fields = fieldsOfType(rows, 'date');
    expect(fields).toEqual(['Due', 'Start']);
    expect(viewDateField({}, fields)).toBe('Due');
    expect(viewDateField({ date: 'Start' }, fields)).toBe('Start');
    expect(viewDateField({}, [])).toBe('');
  });

  it('lays a month out in whole weeks from Monday with each day’s blocks', () => {
    const rows = [
      row('a', { Due: '2026-12-22' }, { Due: 'date' }),
      row('b', { Due: '2026-12-22' }, { Due: 'date' }),
      row('c', { Due: '2026-11-30' }, { Due: 'date' }),
      row('d', { Due: '2027-03-01' }, { Due: 'date' }),
      row('e', {}),
      // Text that looks like a date is not one.
      row('f', { Due: '2026-12-22' }, { Due: 'text' }),
    ];
    const { days, undated } = calendarMonth(rows, 'Due', 2026, 11);
    expect(days.length % 7).toBe(0);
    // 2026-11-30 is a Monday; December 2026 starts on Tuesday.
    expect(days[0].value).toBe('2026-11-30');
    expect(days[0].inMonth).toBe(false);
    expect(days[0].rows.map((r) => r.key)).toEqual(['c']);
    expect(days.at(-1)?.value).toBe('2027-01-03');
    const day = days.find((d) => d.value === '2026-12-22');
    expect(day?.inMonth).toBe(true);
    expect(day?.rows.map((r) => r.key)).toEqual(['a', 'b']);
    expect(days.flatMap((d) => d.rows).map((r) => r.key)).not.toContain('d');
    expect(undated).toBe(2);
  });

  it('keeps early years as written', () => {
    expect(dayNumber('0099-12-31')).toBeLessThan(dayNumber('0100-01-01') ?? 0);
    const { days } = calendarMonth(
      [row('a', { Due: '0099-12-31' }, { Due: 'date' })],
      'Due',
      99,
      11
    );
    expect(days.find((d) => d.rows.length)?.value).toBe('0099-12-31');
  });

  it('places timeline bars on one axis ordered by start', () => {
    const types = { Start: 'date', End: 'date' } as const;
    const rows = [
      row('late', { Start: '2026-01-05', End: '2026-01-10' }, types),
      row('first', { Start: '2026-01-01' }, types),
      row('backwards', { Start: '2026-01-03', End: '2026-01-02' }, types),
      row('none', {}),
    ];
    const { bars, days, undated } = timelineBars(rows, 'Start', 'End');
    expect(days).toBe(10);
    expect(undated).toBe(1);
    expect(bars.map((b) => b.row.key)).toEqual(['first', 'backwards', 'late']);
    expect(bars[0]).toMatchObject({ left: 0, width: 0.1 });
    expect(bars[1]).toMatchObject({ left: 0.2, width: 0.1 });
    expect(bars[2]).toMatchObject({ left: 0.4, width: 0.6 });
  });
});

describe('outline layouts', () => {
  const at = (key: string, depth: number) => ({ ...row(key), depth });

  it('nests each branch under the nearest shallower block above it', () => {
    const tree = outlineTree([
      at('a', 0),
      at('a1', 1),
      at('a1x', 3),
      at('a2', 1),
      at('b', 0),
    ]);
    const shape = (nodes: ReturnType<typeof outlineTree>): unknown =>
      nodes.map((n) => [n.row.key, shape(n.children)]);
    expect(shape(tree)).toEqual([
      [
        'a',
        [
          ['a1', [['a1x', []]]],
          ['a2', []],
        ],
      ],
      ['b', []],
    ]);
  });

  it('keeps a filtered block in its own section', () => {
    const rows = [at('A', 0), at('a1', 1), at('B', 0), at('b1', 1)];
    const visible = new Set(['A', 'a1', 'b1']);
    const shape = (nodes: ReturnType<typeof outlineTree>): unknown =>
      nodes.map((n) => [n.row.key, shape(n.children)]);
    expect(shape(outlineTree(rows, visible))).toEqual([
      ['A', [['a1', []]]],
      ['b1', []],
    ]);
    expect(
      outlineLanes(rows, visible).lanes.map((l) => [
        l.head.key,
        l.rows.map((r) => r.key),
      ])
    ).toEqual([
      ['A', ['a1']],
      ['B', ['b1']],
    ]);
  });

  it('opens one lane per top-level section', () => {
    const { lanes, top } = outlineLanes([
      at('intro', 2),
      at('s1', 1),
      at('s1a', 2),
      at('s1b', 3),
      at('s2', 1),
    ]);
    expect(top).toBe(1);
    expect(lanes.map((l) => [l.head.key, l.rows.map((r) => r.key)])).toEqual([
      ['intro', []],
      ['s1', ['s1a', 's1b']],
      ['s2', []],
    ]);
  });

  it('keeps document order whatever the saved sort', () => {
    const rows = [row('b'), row('a')];
    for (const layout of ['outline', 'lanes', 'mindmap'] as const) {
      const { visible } = projectBlocks(
        rows,
        { ...defaultBlockViewConfig(), layout, sort: 'text' },
        'en'
      );
      expect(visible.map((r) => r.key)).toEqual(['b', 'a']);
    }
  });
});

describe('graph of links', () => {
  it('draws only blocks linked to another visible block', () => {
    const rows = [row('a'), row('b'), row('c'), row('d')];
    const { nodes, links, unlinked, truncated } = graphOf(rows, [
      { source: 'a', target: 'b' },
      { source: 'a', target: 'b' },
      { source: 'b', target: 'c' },
      { source: 'c', target: 'c' },
      { source: 'd', target: 'hidden' },
    ]);
    expect(nodes.map((r) => r.key)).toEqual(['a', 'b', 'c']);
    expect(links).toEqual([
      { from: 'a', to: 'b' },
      { from: 'b', to: 'c' },
    ]);
    expect(unlinked).toBe(1);
    expect(truncated).toBe(false);
  });

  it('lays the same graph out the same way, inside its bounds', () => {
    const keys = ['a', 'b', 'c', 'd'];
    const links = [
      { from: 'a', to: 'b' },
      { from: 'b', to: 'c' },
    ];
    const first = graphLayout(keys, links);
    expect(graphLayout(keys, links)).toEqual(first);
    for (const point of first.positions.values()) {
      expect(point.x).toBeGreaterThanOrEqual(0);
      expect(point.y).toBeGreaterThanOrEqual(0);
      expect(point.x + GRAPH_NODE_WIDTH).toBeLessThanOrEqual(first.width);
      expect(point.y + GRAPH_NODE_HEIGHT).toBeLessThanOrEqual(first.height);
    }
  });

  it('ends each link at the edge of its target box', () => {
    const positions = new Map([
      ['a', { x: 0, y: 0 }],
      ['b', { x: 400, y: 0 }],
      ['c', { x: 10, y: 5 }],
    ]);
    expect(
      graphSegments(
        [
          { from: 'a', to: 'b' },
          { from: 'a', to: 'c' },
        ],
        positions
      )
    ).toEqual([
      {
        x1: GRAPH_NODE_WIDTH / 2,
        y1: GRAPH_NODE_HEIGHT / 2,
        x2: 400,
        y2: GRAPH_NODE_HEIGHT / 2,
      },
    ]);
  });
});

describe('pivot', () => {
  it('counts or sums blocks by two properties', () => {
    const types = { Owner: 'text', Status: 'text', Hours: 'number' } as const;
    const rows = [
      row('a', { Owner: 'Ann', Status: 'Open', Hours: '2' }, types),
      row('b', { Owner: 'Ann', Status: 'Done', Hours: '3.5' }, types),
      row('c', { Owner: 'Bob', Status: 'Open', Hours: 'x' }, types),
      row('d', { Status: 'Open', Hours: '1' }, types),
    ];
    const count = pivotTable(rows, 'field:Owner', 'field:Status');
    expect(count.rows).toEqual(['Ann', 'Bob', '']);
    expect(count.columns).toEqual(['Open', 'Done']);
    expect(count.cell('Ann', 'Open')).toBe(1);
    expect(count.cell('Bob', 'Done')).toBeUndefined();
    expect(count.rowTotals.get('Ann')).toBe(2);
    expect(count.columnTotals.get('Open')).toBe(3);
    expect(count.total).toBe(4);
    const sum = pivotTable(rows, 'field:Owner', 'field:Status', 'Hours');
    expect(sum.cell('Ann', 'Done')).toBe(3.5);
    expect(sum.cell('Bob', 'Open')).toBe(0);
    expect(sum.total).toBe(6.5);
  });

  it('keeps cells apart whatever characters their values hold', () => {
    const rows = [
      row('a', { Owner: 'A\u0000B', Status: 'C' }),
      row('b', { Owner: 'A', Status: 'B\u0000C' }),
    ];
    const count = pivotTable(rows, 'field:Owner', 'field:Status');
    expect(count.cell('A\u0000B', 'C')).toBe(1);
    expect(count.cell('A', 'B\u0000C')).toBe(1);
  });

  it('shows the last page when a filter leaves fewer values', () => {
    const values = ['a', 'b', 'c', 'd', 'e'];
    expect(pivotPage(values, 1, 2)).toEqual({
      values: ['c', 'd'],
      page: 1,
      last: 2,
      start: 2,
    });
    expect(pivotPage(values.slice(0, 3), 2, 2).values).toEqual(['c']);
    expect(pivotPage([], 2, 2)).toEqual({
      values: [],
      page: 0,
      last: 0,
      start: 0,
    });
  });
});

describe('map', () => {
  const at = (text: string, value: string, type: 'location' | 'text') => ({
    ...row(text, {}),
    text,
    fields: { Where: value },
    fieldTypes: { Where: type },
  });

  it('reads a location as decimal latitude and longitude', () => {
    expect(parsePlace('48.8584, 2.2945')).toEqual({
      lat: 48.8584,
      lng: 2.2945,
    });
    expect(parsePlace(' -33.86 151.21 ')).toEqual({ lat: -33.86, lng: 151.21 });
    for (const value of ['', 'Paris', '91, 0', '0, 181', '48.8584', '1, 2, 3'])
      expect(parsePlace(value)).toBeUndefined();
    const save = (value: string) =>
      validateBlockData({
        tags: [],
        fields: [{ name: 'Where', type: 'location', value }],
      });
    expect(save('48.8584, 2.2945')).toBeDefined();
    expect(save('')).toBeDefined();
    expect(save('Paris')).toBeUndefined();
  });

  it('places only blocks that store the property as a location', () => {
    const rows = [
      at('Tower', '48.8584, 2.2945', 'location'),
      at('Note', '48.8584, 2.2945', 'text'),
      at('Later', '', 'location'),
    ];
    expect(placedRows(rows, 'Where').map((p) => p.row.text)).toEqual(['Tower']);
    const fields = fieldsOfType(rows, 'location');
    expect(viewPlaceField({}, fields)).toBe('Where');
    expect(viewPlaceField({ place: 'Home' }, fields)).toBe('Home');
  });

  it('joins pins that would overlap and keeps every block in one pin', () => {
    const points = placedRows(
      [
        at('Tower', '48.8584, 2.2945', 'location'),
        at('Louvre', '48.8606, 2.3376', 'location'),
        at('Kremlin', '55.752, 37.6175', 'location'),
      ],
      'Where'
    );
    const names = (zoom: number) =>
      groupPins(points, zoom).map((pin) => pin.members.map((p) => p.row.text));
    expect(names(4)).toEqual([['Tower', 'Louvre'], ['Kremlin']]);
    expect(names(14)).toEqual([['Tower'], ['Louvre'], ['Kremlin']]);
    expect(placeBounds(points)).toEqual([
      [2.2945, 48.8584],
      [37.6175, 55.752],
    ]);
  });
});

describe('kanban', () => {
  it('groups cards by the column property and moves only property values', () => {
    const rows = [
      row('a', { Status: 'Open' }),
      row('b', { Status: 'Done' }),
      row('c', {}),
      row('d', { Status: 'Open' }),
    ];
    const { groups } = projectBlocks(
      rows,
      { ...defaultBlockViewConfig(), layout: 'kanban', group: 'field:Status' },
      'en'
    );
    expect([...groups].map(([k, v]) => [k, v.map((r) => r.key)])).toEqual([
      ['Open', ['a', 'd']],
      ['Done', ['b']],
      ['', ['c']],
    ]);
    expect(kanbanField('field:Status')).toBe('Status');
    expect(kanbanField('tag')).toBeUndefined();
    expect(kanbanField('calc:Total')).toBeUndefined();
  });
});

describe('switching layouts', () => {
  it('reprojects loaded rows within 150 ms at the 95th percentile', () => {
    const rows = Array.from({ length: 5000 }, (_, i) =>
      row(
        String(i),
        {
          Status: ['Open', 'Doing', 'Done'][i % 3],
          Start: `2026-${String((i % 12) + 1).padStart(2, '0')}-${String((i % 28) + 1).padStart(2, '0')}`,
        },
        { Status: 'text', Start: 'date' }
      )
    );
    const base: BlockViewConfig = {
      ...defaultBlockViewConfig(),
      group: 'field:Status',
      sort: 'field:Start',
      date: 'Start',
    };
    const edges = rows
      .slice(0, 400)
      .map((r, i) => ({ source: r.key, target: String((i * 7 + 1) % 400) }));
    const times: number[] = [];
    for (let i = 0; i < 10; i++) {
      for (const layout of BLOCK_LAYOUTS) {
        const started = performance.now();
        const { visible } = projectBlocks(rows, { ...base, layout }, 'en');
        if (layout === 'calendar') calendarMonth(visible, 'Start', 2026, 5);
        if (layout === 'timeline') timelineBars(visible, 'Start');
        if (layout === 'pivot')
          pivotTable(visible, 'field:Status', 'field:Start');
        if (layout === 'graph') {
          const graph = graphOf(visible, edges);
          graphLayout(
            graph.nodes.map((r) => r.key),
            graph.links
          );
        }
        times.push(performance.now() - started);
      }
    }
    times.sort((a, b) => a - b);
    expect(times[Math.floor(times.length * 0.95)]).toBeLessThan(150);
  }, 30_000);
});
