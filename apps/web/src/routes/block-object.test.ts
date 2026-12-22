import { err, ok } from 'neverthrow';
import { describe, expect, it } from 'vitest';
import { blockObjectTarget } from './block-object';

describe('blockObjectTarget', () => {
  it('opens the document that holds the block now, at the block', () => {
    expect(
      blockObjectTarget(
        ok({
          objectId: '019f148f-2a38-7f56-8944-ee118e48d27c',
          documentId: 'doc 2',
          nodeId: 'V1StGXR8_Z5',
          kind: 'paragraph',
        })
      )
    ).toEqual({ type: 'open', href: '/md/doc%202?node_id=V1StGXR8_Z5' });
  });

  it('reads a link the person cannot view as missing', () => {
    expect(blockObjectTarget(err([{ code: 'NOT_FOUND' }]))).toEqual({
      type: 'missing',
    });
  });

  it('offers a retry for any other failure, not a missing block', () => {
    expect(blockObjectTarget(err([{ code: 'NETWORK_ERROR' }]))).toEqual({
      type: 'failed',
    });
  });
});
