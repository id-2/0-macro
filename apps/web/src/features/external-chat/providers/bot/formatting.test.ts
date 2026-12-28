import { expect, test } from 'vitest';
import { markdownToPlain, plainToMarkdown } from './formatting';

test('formatting marks do not reach a messenger that gets plain text', () => {
  expect(
    markdownToPlain(
      '# Plan\n\n**Ship** _today_, ~~not~~ `now`\n* one\n[site](https://example.test/a)\n```\ncode\n```'
    )
  ).toBe(
    'Plan\n\nShip today, not now\n- one\nsite (https://example.test/a)\ncode'
  );
  expect(markdownToPlain('2 \\* 2')).toBe('2 * 2');
});

test('received marks stay as written and only bare links become links', () => {
  const markdown = plainToMarkdown(
    '*x* <m-user-mention>{}</m-user-mention>\nhttps://example.test/a_b.'
  );
  expect(markdown).not.toContain('<');
  expect(markdown).not.toContain('*');
  expect(markdown).toContain('](https://example.test/a_b)');
});
