// @vitest-environment node
import fs from 'node:fs';
import { URL } from 'node:url';
import vm from 'node:vm';
import { describe, expect, it } from 'vitest';
import {
  compactEdgeRedirects,
  openInstallerRedirects,
} from '../../../infra/stacks/website/edge-redirects';
import availability from '../seo/availability.json';
import downloadRedirects from '../seo/download-redirects.json';
import redirects from '../seo/page-redirects.json';

const handlerSource = fs
  .readFileSync(
    new URL(
      '../../../infra/stacks/website/wwwRedirect/handler.js',
      import.meta.url
    ),
    'utf8'
  )
  .replace(
    '__PAGE_REDIRECTS__',
    JSON.stringify(compactEdgeRedirects(redirects))
  );
const sourceWith = (open: readonly string[]) =>
  handlerSource.replace(
    '__DOWNLOAD_REDIRECTS__',
    JSON.stringify(openInstallerRedirects(downloadRedirects, open))
  );
const handlerWith = (open: readonly string[]) =>
  vm.runInNewContext(`${sourceWith(open)}; handler`);
const source = sourceWith(Object.keys(downloadRedirects));
const handler = handlerWith(availability.installers);

describe('consolidated website redirects', () => {
  it('fits CloudFront’s function size limit', () => {
    expect(Buffer.byteLength(source)).toBeLessThan(10_000);
  });
  it('redirects all retired paths directly and preserves repeated query values', () => {
    for (const [from, to] of Object.entries(redirects)) {
      expect(redirects).not.toHaveProperty(to);
      const variants = from.endsWith('.md')
        ? [from]
        : [from, `${from}/`, `${from}/index.html`];
      for (const uri of variants) {
        const response = handler({
          request: {
            uri,
            headers: { host: { value: 'www.rox.one' } },
            cookies: {},
            querystring: {
              tag: { multiValue: [{ value: 'a' }, { value: 'b%20c' }] },
            },
          },
        });
        expect(response.statusCode).toBe(308);
        expect(response.headers.location.value).toBe(
          `https://rox.one${to}?tag=a&tag=b%20c`
        );
      }
    }
  });
  it('leaves active pages on their existing index rewrite path', () => {
    const response = handler({
      request: {
        uri: '/tasks',
        headers: { host: { value: 'rox.one' } },
        cookies: {},
        querystring: {},
      },
    });
    expect(response.uri).toBe('/tasks/index.html');
  });
  it('sends an installer that is not published to the download page', () => {
    const closed = handlerWith(['/download/mac']);
    const visit = (uri: string) =>
      closed({
        request: {
          uri,
          headers: { host: { value: 'rox.one' } },
          cookies: {},
          querystring: {},
        },
      });
    expect(visit('/download/linux').headers.location.value).toBe('/download');
    expect(visit('/download/linux').statusCode).toBe(302);
    expect(visit('/download/mac').headers.location.value).toContain('.dmg');
  });
  it('knows every installer it opens', () => {
    for (const path of availability.installers)
      expect(Object.keys(downloadRedirects)).toContain(path);
  });
  it('sends published installers to the fixed-name assets on desktop-stable', () => {
    const handler = handlerWith(Object.keys(downloadRedirects));
    expect(Object.keys(downloadRedirects).sort()).toEqual([
      '/download/linux',
      '/download/mac',
      '/download/mac-intel',
    ]);
    for (const [from, to] of Object.entries(downloadRedirects)) {
      expect(to).toMatch(
        /^https:\/\/github\.com\/rox-one\/rox\/releases\/download\/desktop-stable\/Rox-[\w.-]+$/
      );
      for (const host of ['rox.one', 'www.rox.one']) {
        for (const uri of [from, `${from}/`]) {
          const response = handler({
            request: {
              uri,
              headers: { host: { value: host } },
              cookies: {},
              querystring: { ref: { value: 'home' } },
            },
          });
          // Temporary, so browsers and caches never pin a moved target.
          expect(response.statusCode).toBe(302);
          expect(response.headers.location.value).toBe(to);
          expect(response.headers['cache-control'].value).toBe('no-store');
        }
      }
    }
  });
  it('keeps the download page itself on its index rewrite path', () => {
    const response = handler({
      request: {
        uri: '/download',
        headers: { host: { value: 'rox.one' } },
        cookies: {},
        querystring: {},
      },
    });
    expect(response.uri).toBe('/download/index.html');
  });
});
