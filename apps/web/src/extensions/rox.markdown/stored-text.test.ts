import { describe, expect, it } from 'vitest';
import { decodeStoredText, splitStoredText } from './stored-text';

describe('splitStoredText', () => {
  it('sets a leading properties block apart, with its line endings', () => {
    expect(splitStoredText('---\r\ntitle: A\r\n---\r\n\r\nBody\r\n')).toEqual({
      frontMatter: '---\r\ntitle: A\r\n---\r\n\r\n',
      body: 'Body\r\n',
      ending: '\r\n',
    });
  });

  it('leaves text between two rules in the body', () => {
    const text = '---\n\nA quote\n\n---\n\nBody';
    expect(splitStoredText(text)).toEqual({
      frontMatter: '',
      body: text,
      ending: '',
    });
  });
});

it('refuses a file in another encoding', () => {
  expect(() =>
    decodeStoredText(new Uint8Array([0xcf, 0xf0, 0xe8]).buffer)
  ).toThrow(TypeError);
});
