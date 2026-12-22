import { describe, expect, it } from 'vitest';
import { automationRequest } from './automate-request';
import { MAX_DESCRIPTION_CHARS } from './core/routine-draft';

describe('automating a chat request', () => {
  it('drafts from the text the person wrote, without attachments', () => {
    expect(
      automationRequest([
        { kind: 'text', text: '  Every Friday, report my done tasks.' },
        { kind: 'image' },
        { kind: 'text', text: 'Post it in #team. ' },
      ])
    ).toBe('Every Friday, report my done tasks.\nPost it in #team.');
  });

  it('keeps a long request within what the composer drafts from', () => {
    const request = automationRequest([
      { kind: 'text', text: 'x'.repeat(MAX_DESCRIPTION_CHARS + 50) },
    ]);
    expect(request).toHaveLength(MAX_DESCRIPTION_CHARS);
  });

  it('has nothing to automate without text', () => {
    expect(automationRequest([{ kind: 'image' }])).toBeUndefined();
    expect(automationRequest([{ kind: 'text', text: '   ' }])).toBeUndefined();
  });
});
