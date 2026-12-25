import { type BlockQueryItem, searchClient } from '@service-search/client';
import { ok } from 'neverthrow';
import { describe, expect, it, vi } from 'vitest';
import {
  blockQueryRequest,
  blockQueryRows,
  WORKSPACE_ROW_LIMIT,
} from './block-query';
import { fetchAllRelated } from './block-related';
import {
  deriveRows,
  indexRelated,
  parseRollup,
  ROLLUP_OPS,
  rollupSources,
  validRelation,
} from './block-rollups';
import { defaultBlockViewConfig, projectBlocks } from './block-views';

const item = (over: Partial<BlockQueryItem>): BlockQueryItem => ({
  documentId: 'doc-a',
  documentName: 'Plan',
  nodeId: 'n1',
  kind: 'paragraph',
  text: 'Ship the release',
  tags: ['todo'],
  fields: [],
  ...over,
});

describe('views across documents', () => {
  it('narrows the index query by tag and by fields every row must equal', () => {
    const condition = (column: string, op: 'equals' | 'contains') => ({
      column,
      op,
      value: 'Open',
    });
    const rules = {
      match: 'all' as const,
      formulas: [],
      conditions: [
        condition('field:State', 'equals'),
        condition('field:Owner', 'contains'),
        condition('text', 'contains'),
      ],
    };
    expect(
      blockQueryRequest({
        ...defaultBlockViewConfig(),
        tag: ' todo ',
        query: 'release',
        rules,
      })
    ).toEqual({
      tags: ['todo'],
      // A rollup named State would hold settings, not the value it shows.
      fields: [
        { name: 'State', op: 'any_of', values: ['Open'], orDerived: true },
      ],
      limit: WORKSPACE_ROW_LIMIT,
    });
    // Either of several conditions can admit a row the index would drop.
    expect(
      blockQueryRequest({
        ...defaultBlockViewConfig(),
        rules: { ...rules, match: 'any' },
      })
    ).toEqual({ tags: [], fields: [], limit: WORKSPACE_ROW_LIMIT });
  });

  it('keeps blocks with the same id in different documents apart and types known fields', () => {
    const rows = blockQueryRows([
      item({
        fields: [
          { name: 'Estimate', type: 'number', value: '3' },
          { name: 'Odd', type: 'formula', value: 'x' },
        ],
      }),
      item({ documentId: 'doc-b', documentName: 'Notes', text: 'Draft' }),
    ]);
    expect(rows.map((r) => r.key)).toEqual(['doc-a:n1', 'doc-b:n1']);
    expect(rows[0].fields).toEqual({ Estimate: '3', Odd: 'x' });
    expect(rows[0].fieldTypes).toEqual({ Estimate: 'number' });
    expect(rows[1].source).toEqual({
      documentId: 'doc-b',
      documentName: 'Notes',
    });
  });

  it('filters and sorts rows from several documents like rows of one document', () => {
    const rows = blockQueryRows([
      item({
        nodeId: 'a',
        fields: [{ name: 'P', type: 'number', value: '10' }],
      }),
      item({
        documentId: 'doc-b',
        nodeId: 'b',
        fields: [{ name: 'P', type: 'number', value: '2' }],
      }),
      item({ documentId: 'doc-c', nodeId: 'c', text: 'Unrelated' }),
    ]);
    const view = projectBlocks(
      rows,
      { ...defaultBlockViewConfig(), query: 'RELEASE', sort: 'field:P' },
      'en'
    );
    expect(view.visible.map((r) => r.key)).toEqual(['doc-b:b', 'doc-a:a']);
  });
});

describe('relations and rollups', () => {
  const rollup = (op: string, property = 'Amount', of = 'project-1') =>
    JSON.stringify({ of, relation: 'Project', property, op });
  const expense = (nodeId: string, amount: string, ...projects: string[]) =>
    item({
      nodeId,
      fields: [
        { name: 'Amount', type: 'number', value: amount },
        ...projects.map((value) => ({
          name: 'Project',
          type: 'relation',
          value,
        })),
      ],
    });
  const project = (value: string) =>
    blockQueryRows([
      item({
        nodeId: 'project',
        fields: [{ name: 'Total', type: 'rollup', value }],
      }),
    ]);
  const total = (value: string, expenses: BlockQueryItem[]) =>
    deriveRows(project(value), {
      name: (id) => id,
      related: indexRelated(blockQueryRows(expenses)),
    })[0].fields.Total;

  it('combines the numbers of the blocks that name the rollup’s block', () => {
    const expenses = [
      expense('a', '0.1', 'project-1'),
      expense('b', '0.2', 'project-2', 'project-1'),
      expense('c', '', 'project-1'),
      expense('d', '900', 'project-2'),
    ];
    expect(ROLLUP_OPS.map((op) => total(rollup(op), expenses))).toEqual([
      '0.3',
      '3',
      '0.15',
      '0.1',
      '0.2',
    ]);
    // Nothing to combine: no blocks add up to zero but have no average.
    expect(ROLLUP_OPS.map((op) => total(rollup(op), []))).toEqual([
      '0',
      '0',
      '',
      '',
      '',
    ]);
    // Text that looks like a number is not one.
    expect(
      total(rollup('sum'), [
        item({
          fields: [
            { name: 'Amount', type: 'text', value: '5' },
            { name: 'Project', type: 'relation', value: 'project-1' },
          ],
        }),
      ])
    ).toBe('0');
  });

  it('shows no total before every related block is known', () => {
    const [row] = deriveRows(project(rollup('sum')), {
      name: (id) => id,
      related: undefined,
    });
    expect(row.fields.Total).toBe('');
    expect(row.derived).toEqual(['Total']);
  });

  it('names related blocks and filters by the shown values', () => {
    const rows = deriveRows(
      blockQueryRows([expense('a', '1', 'project-1', 'project-2')]),
      { name: (id) => `Name of ${id}`, related: undefined }
    );
    expect(rows[0].fields.Project).toBe('Name of project-1, Name of project-2');
    expect(rows[0].fieldTypes?.Project).toBe('text');

    const projects = deriveRows(project(rollup('sum')), {
      name: (id) => id,
      related: indexRelated(blockQueryRows([expense('a', '70', 'project-1')])),
    });
    const above = (value: string) =>
      projectBlocks(
        projects,
        {
          ...defaultBlockViewConfig(),
          rules: {
            match: 'all',
            formulas: [],
            conditions: [{ column: 'field:Total', op: 'gt', value }],
          },
        },
        'en'
      ).visible.length;
    expect([above('60'), above('70')]).toEqual([1, 0]);
  });

  it('asks once for all the blocks that rollups need', () => {
    const rows = [
      ...project(rollup('sum')),
      ...project(rollup('count', '')),
      ...project(rollup('max', 'Amount', 'project-2')),
      ...project(rollup('sum', '')),
    ];
    expect(rollupSources(rows)).toEqual([
      { relation: 'Project', ids: ['project-1', 'project-2'] },
    ]);
  });

  it('rejects settings that cannot be calculated', () => {
    expect(parseRollup(rollup('count', ''))).toBeDefined();
    for (const value of [
      '',
      '5',
      rollup('sum', ''),
      rollup('median'),
      rollup('sum', 'Amount', ''),
    ])
      expect(parseRollup(value)).toBeUndefined();
    expect(validRelation('a-1 b_2')).toBe(true);
    expect(validRelation('Ship the release!')).toBe(false);
    const many = Array.from({ length: 65 }, (_, i) => `id-${i}`);
    expect(validRelation(many.slice(1).join(' '))).toBe(true);
    expect(validRelation(many.join(' '))).toBe(false);
  });

  it('reads related blocks page by page and gives no part of too many', async () => {
    const search = vi.spyOn(searchClient, 'searchBlocks');
    const next = { documentId: 'doc-a', nodeId: 'a' };
    const sources = [{ relation: 'Project', ids: ['project-1'] }];
    search
      .mockResolvedValueOnce(
        ok({ items: [expense('a', '1', 'project-1')], nextAfter: next })
      )
      .mockResolvedValueOnce(
        ok({ items: [expense('b', '2', 'project-1')], nextAfter: null })
      );
    const rows = await fetchAllRelated(sources);
    expect(rows?.map(({ id }) => id)).toEqual(['a', 'b']);
    expect(search.mock.calls.map(([request]) => request.after)).toEqual([
      { documentId: '', nodeId: '' },
      next,
    ]);

    search.mockClear();
    search.mockResolvedValue(ok({ items: [], nextAfter: next }));
    expect(await fetchAllRelated(sources)).toBeNull();
    expect(search).toHaveBeenCalledTimes(20);

    // An older service does not say whether there is more.
    search.mockResolvedValue(ok({ items: [] }));
    await expect(fetchAllRelated(sources)).rejects.toThrow();
    search.mockRestore();
  });
});
