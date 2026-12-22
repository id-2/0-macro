import type { BlockQueryItem } from '@service-search/client';
import { describe, expect, it } from 'vitest';
import {
  blockQueryRequest,
  blockQueryRows,
  WORKSPACE_ROW_LIMIT,
} from './block-query';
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
      fields: [{ name: 'State', op: 'any_of', values: ['Open'] }],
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
