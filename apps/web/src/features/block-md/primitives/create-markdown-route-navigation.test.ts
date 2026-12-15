import { describe, expect, it } from 'vitest';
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

  it('asks for nothing when the route names no place', () => {
    expect(markdownRouteLocation(search({}), 'doc')).toBeUndefined();
  });
});
