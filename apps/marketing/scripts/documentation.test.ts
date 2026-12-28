import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { docsHref, isDocsAsset, resolveAvailability } from './documentation';

describe('documentation URLs', () => {
  it('moves legacy guide links while retaining queries and headings', () => {
    expect(
      docsHref('https://docs.rox.one/product/tasks?from=guide#status')
    ).toBe('/docs/product/tasks?from=guide#status');
    expect(docsHref('/')).toBe('/docs');
    expect(docsHref('/index')).toBe('/docs');
    expect(docsHref('../concepts/mentions.mdx#sharing', 'product/email')).toBe(
      '/docs/concepts/mentions#sharing'
    );
  });
  it('keeps in-page, external, and email links intact', () => {
    for (const url of [
      '#sharing',
      'mailto:support@rox.one',
      'https://rox.one/app/signup',
      'https://github.com/rox-one/rox',
    ])
      expect(docsHref(url)).toBe(url);
  });
  it('keeps page anchors and follows moved pages', () => {
    expect(docsHref('#sharing', 'product/email')).toBe('#sharing');
    expect(docsHref('/product/folders')).toBe('/docs/product/drive');
    expect(docsHref('/permissions#tasks')).toBe('/docs/product/sharing#tasks');
  });
  it('uses the same asset paths for dev and production', () => {
    expect(docsHref('/images/email.png')).toBe('/docs-assets/images/email.png');
    expect(docsHref('/videos/demo.mp4')).toBe('/docs-assets/videos/demo.mp4');
    expect(docsHref('https://rox.one/video/tutorials/docs.mp4')).toBe(
      '/video/tutorials/docs.mp4'
    );
    expect(docsHref('https://rox.one/video/tutorials/docs-poster.jpg')).toBe(
      '/video/tutorials/docs-poster.jpg'
    );
    expect(docsHref('/video/tutorials/docs.mp4')).toBe(
      '/video/tutorials/docs.mp4'
    );
  });
});

it('does not expose source files through asset path traversal', () => {
  const root = path.resolve(import.meta.dirname, '../../docs');
  expect(isDocsAsset(path.join(root, 'images/email.png'))).toBe(true);
  expect(isDocsAsset(path.join(root, 'images/../docs.json'))).toBe(false);
  expect(
    isDocsAsset(path.join(root, 'images/../../marketing/package.json'))
  ).toBe(false);
});

it('keeps only the text of the guides that is true today', () => {
  const guide =
    'Intro.\n\n<Soon of="mcp">\n  Not yet.\n</Soon>\n\n<Open of="mcp">\n  Connect it.\n</Open>\n';
  expect(resolveAvailability(guide, { mcp: false })).toBe(
    'Intro.\n\nNot yet.\n\n'
  );
  expect(resolveAvailability(guide, { mcp: true })).toBe(
    'Intro.\n\n\nConnect it.\n'
  );
});
