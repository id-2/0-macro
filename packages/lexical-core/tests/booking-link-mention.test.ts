import {
  $convertFromMarkdownString,
  $convertToMarkdownString,
} from '@lexical/markdown';
import { $getRoot, createEditor } from 'lexical';
import { describe, expect, it } from 'vitest';
import { SupportedNodeTypes } from '../node-list';
import {
  isMacroBookingUrl,
  parseBookingUrl,
} from '../nodes/BookingLinkMentionNode';
import { INTERNAL_TRANSFORMERS } from '../transformers';

describe('booking links', () => {
  it.each([
    'https://app.rox.one/app/book/profile/intro',
    'https://rox.one/app/book/profile/intro',
    'https://www.rox.one/app/book/profile/intro',
    'https://dev.rox.one/app/book/profile/intro?from=mail',
    'http://localhost:3000/app/book/profile/intro',
  ])('reads %s', (url) => {
    expect(parseBookingUrl(url)).toEqual({
      profileId: 'profile',
      slug: 'intro',
    });
  });

  it.each([
    'https://rox.one.example.com/app/book/profile',
    'https://notrox.one/app/book/profile',
    'https://docs.rox.one/app/book/profile',
    'https://example.com/?to=https://rox.one/app/book/profile',
  ])('leaves %s alone', (url) => {
    expect(isMacroBookingUrl(url)).toBe(false);
  });

  it('keeps the meeting type through a saved document', () => {
    const saved =
      '<m-booking-link-mention>{"profileId":"profile","slug":"intro","label":"Intro","url":"https://app.rox.one/app/book/profile/intro"}</m-booking-link-mention>';
    const editor = createEditor({ nodes: SupportedNodeTypes });
    let reopened = '';
    editor.update(
      () => {
        $getRoot().clear();
        $convertFromMarkdownString(saved, INTERNAL_TRANSFORMERS);
        reopened = $convertToMarkdownString(INTERNAL_TRANSFORMERS);
      },
      { discrete: true }
    );
    expect(reopened).toBe(saved);
  });
});
