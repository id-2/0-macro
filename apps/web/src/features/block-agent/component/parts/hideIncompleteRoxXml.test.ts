import { describe, expect, it } from 'vitest';
import {
  hideIncompleteRoxXml,
  stripLeakedReasoningTags,
} from './hideIncompleteRoxXml';

describe('hideIncompleteRoxXml', () => {
  const complete =
    '<m-document-mention>{"documentId":"abc","documentName":"","blockName":"md","blockParams":{}}</m-document-mention>';

  it('leaves complete mention tags intact', () => {
    expect(hideIncompleteRoxXml(`See ${complete}.`)).toBe(`See ${complete}.`);
  });

  it('strips a trailing unclosed mention tag', () => {
    expect(
      hideIncompleteRoxXml(`See ${complete.slice(0, complete.indexOf('{'))}`)
    ).toBe('See ');
  });

  it('keeps completed chips and surrounding prose before an unfinished chip', () => {
    expect(
      hideIncompleteRoxXml(
        `Before ${complete} after. Next <m-document-mention>{"documentId":"partial`
      )
    ).toBe(`Before ${complete} after. Next `);
  });

  it.each([
    '<m-document-ment',
    '<m-document-mention>',
    '<m-document-mention>{"documentId":"partial',
    '<m-document-mention>{"documentId":"abc"}</m-document-',
    '<m-user-mention>{"userId":"partial',
    '<m-agent-session-mention>{"id":"partial',
  ])('hides a response cut off at %s', (partial) => {
    expect(hideIncompleteRoxXml(`See ${partial}`)).toBe('See ');
  });

  it('strips a trailing bare open prefix', () => {
    expect(hideIncompleteRoxXml('See <m-document-ment')).toBe('See ');
  });

  it.each([
    'Use `<m-document-mention>` as the tag name.',
    'Use ``<m-document-mention>`` as the tag name.',
    'Example:\n```xml\n<m-document-mention>{"documentId":"example"}\n```\nAfter.',
    'Example:\n```xml\n<m-document-mention>{"documentId":"unfinished',
    'Example:\n````xml\n```\n<m-document-mention>\n````\nAfter.',
  ])('preserves literal Macro XML in code: %s', (text) => {
    expect(hideIncompleteRoxXml(text)).toBe(text);
  });

  it('still hides an unfinished chip after a closed code example', () => {
    const before = 'Use `<m-document-mention>` as the tag name. See ';
    expect(
      hideIncompleteRoxXml(`${before}<m-document-mention>{"documentId":`)
    ).toBe(before);
    const fenced = '```xml\n<m-document-mention>\n```\nSee ';
    expect(hideIncompleteRoxXml(`${fenced}<m-user-mention>{"userId":`)).toBe(
      fenced
    );
  });

  it('does not treat an escaped backtick or an unclosed inline span as code', () => {
    expect(hideIncompleteRoxXml('Use \\`<m-document-mention>')).toBe('Use \\`');
    expect(hideIncompleteRoxXml('Use `<m-document-mention>')).toBe('Use `');
  });

  it('leaves text with no mention markup alone', () => {
    expect(hideIncompleteRoxXml('plain reply')).toBe('plain reply');
  });
});

describe('stripLeakedReasoningTags', () => {
  it('discards leaked pre-</think> draft when final answer follows', () => {
    expect(
      stripLeakedReasoningTags(
        'Привет! $$ 2 + 2 = 4 $$\n</think>\n\nПривет! $$ 2 + 2 = 4 $$'
      )
    ).toBe('Привет! $$ 2 + 2 = 4 $$');
  });

  it('strips complete <think>...</think> blocks', () => {
    expect(
      stripLeakedReasoningTags(
        '<think>internal reasoning</think>\n\nFinal answer'
      )
    ).toBe('Final answer');
  });

  it('handles streaming unclosed <think> and trailing </think>', () => {
    expect(
      stripLeakedReasoningTags('<think>thinking...', { inFlight: true })
    ).toBe('');
    expect(
      stripLeakedReasoningTags('Привет! \n</think>\n', { inFlight: true })
    ).toBe('');
    expect(
      stripLeakedReasoningTags('Draft\n</think>', { inFlight: false })
    ).toBe('Draft');
  });

  it('preserves <think> and </think> inside inline and fenced code', () => {
    const inline = 'Literal `<think>` and `</think>` tags.';
    expect(stripLeakedReasoningTags(inline)).toBe(inline);
    const fenced = '```xml\n<think>keep</think>\n```\nAfter.';
    expect(stripLeakedReasoningTags(fenced)).toBe(fenced);
  });
});
