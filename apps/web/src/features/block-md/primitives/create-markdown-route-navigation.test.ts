import { describe, expect, it } from 'vitest';
import {
  blockViewLink,
  blockViewName,
  blockViewParams,
  embeddedViewName,
} from '../block-view-link';
import {
  markdownCommentRoute,
  markdownDetailSearch,
  markdownDetailSearchCodec,
} from '../markdown-route';
import { markdownRouteLocation } from './create-markdown-route-navigation';

const search = (fields: Partial<Record<string, string>>) => ({
  documentId: '',
  nodeId: '',
  commentId: '',
  view: '',
  ...fields,
});

describe('markdownRouteLocation', () => {
  it('opens the comment a route names for this document', () => {
    expect(
      markdownRouteLocation(
        search({ documentId: 'doc', commentId: 'comment' }),
        'doc'
      )
    ).toEqual({ comment_id: 'comment' });
  });

  it('keeps a search hit to its place', () => {
    expect(
      markdownRouteLocation(
        search({ documentId: 'doc', nodeId: 'node' }),
        'doc'
      )
    ).toEqual({ node_id: 'node' });
  });

  it('leaves a request for another document alone', () => {
    expect(
      markdownRouteLocation(
        search({ documentId: 'other', commentId: 'comment' }),
        'doc'
      )
    ).toBeUndefined();
  });

  it('restores a block link after a touch remount and ignores other documents', () => {
    const search = markdownCommentRoute({
      type: 'md',
      id: 'doc',
      params: { node_id: 'stable' },
    });
    const persisted = search?.[markdownDetailSearch.namespace];
    if (!persisted) throw new Error('Missing route search');
    const { value } = markdownDetailSearchCodec.parse(persisted);
    expect(markdownRouteLocation(value, 'doc')).toEqual({ node_id: 'stable' });
    expect(markdownRouteLocation(value, 'another')).toBeUndefined();
    expect(
      markdownCommentRoute({
        type: 'pdf',
        id: 'doc',
        params: { node_id: 'stable' },
      })
    ).toBeUndefined();
  });

  it('opens the saved view a tab or a touch page was opened on', () => {
    const search = markdownCommentRoute({
      type: 'md',
      id: 'doc',
      params: blockViewParams('doc', 'Open tasks'),
    });
    const persisted = search?.[markdownDetailSearch.namespace];
    if (!persisted) throw new Error('Missing route search');
    const { value } = markdownDetailSearchCodec.parse(persisted);
    expect(markdownRouteLocation(value, 'doc')).toEqual(
      blockViewParams('doc', 'Open tasks')
    );
    expect(markdownRouteLocation(value, 'another')).toBeUndefined();
  });

  it('asks for nothing when the route names no place', () => {
    expect(markdownRouteLocation(search({}), 'doc')).toBeUndefined();
  });
});

describe('links to a saved view', () => {
  it('round-trips a name with URL characters through the link', () => {
    const name = 'Q1/Q2: 50% & more?';
    const value = new URL(blockViewLink('doc', name)).searchParams.get(
      'block_view'
    );
    expect(blockViewName(value ?? undefined, 'doc')).toBe(name);
  });

  it('names no view of a document opened later under the same URL', () => {
    const { block_view: value } = blockViewParams('doc', 'Tasks');
    expect(blockViewName(value, 'another')).toBeUndefined();
    expect(blockViewName('doc/', 'doc')).toBeUndefined();
    expect(blockViewName(undefined, 'doc')).toBeUndefined();
  });

  it('embeds only documents that name one of their own views', () => {
    const blockParams = blockViewParams('doc', 'Tasks');
    expect(
      embeddedViewName({ blockName: 'md', documentId: 'doc', blockParams })
    ).toBe('Tasks');
    expect(
      embeddedViewName({ blockName: 'pdf', documentId: 'doc', blockParams })
    ).toBeUndefined();
    expect(
      embeddedViewName({ blockName: 'md', documentId: 'doc' })
    ).toBeUndefined();
  });
});
