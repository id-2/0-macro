import { OPEN } from '@core/constant/availability';
import downloadRedirects from '@download-redirects';
import { describe, expect, it } from 'vitest';
import {
  DESKTOP_DOWNLOAD_URLS,
  type DesktopPlatform,
  desktopInstallers,
  detectDesktopPlatform,
  publishedInstallers,
  readMacArchitecture,
} from './desktop-downloads';

describe('detectDesktopPlatform', () => {
  it.each([
    ['Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)', 'macos'],
    ['Mozilla/5.0 (X11; Linux x86_64)', 'linux'],
    ['Mozilla/5.0 (X11; Ubuntu; Linux x86_64; rv:131.0)', 'linux'],
    ['Mozilla/5.0 (Linux; Android 14; Pixel 8)', undefined],
    ['Mozilla/5.0 (X11; CrOS x86_64)', undefined],
    ['Mozilla/5.0 (Windows NT 10.0; Win64; x64)', undefined],
    ['Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)', undefined],
    ['', undefined],
  ])('reads %s as %s', (userAgent, platform) => {
    expect(detectDesktopPlatform(userAgent)).toBe(platform);
  });
});

describe('DESKTOP_DOWNLOAD_URLS', () => {
  it('links every installer to a website redirect', () => {
    for (const url of Object.values(DESKTOP_DOWNLOAD_URLS))
      expect(Object.keys(downloadRedirects)).toContain(new URL(url).pathname);
  });
});

describe('publishedInstallers', () => {
  it('offers only the installers the switch opens', () => {
    expect(publishedInstallers([])).toEqual([]);
    expect(publishedInstallers(['/download/linux', '/download/mac'])).toEqual([
      'macos',
      'linux',
    ]);
  });

  it('reads only paths that name an installer', () => {
    // A typo in the switch would silently keep an installer closed.
    expect(publishedInstallers()).toHaveLength(OPEN.installers.length);
  });
});

describe('readMacArchitecture', () => {
  const answering = (value: Promise<{ architecture?: string }>) => ({
    getHighEntropyValues: () => value,
  });

  it.each([
    ['arm', 'arm'],
    ['x86', 'x86'],
    ['', undefined],
    [undefined, undefined],
  ])('reads %s as %s', async (architecture, expected) => {
    expect(
      await readMacArchitecture(answering(Promise.resolve({ architecture })))
    ).toBe(expected);
  });

  it('knows nothing without the hint or when the browser refuses it', async () => {
    expect(await readMacArchitecture(undefined)).toBeUndefined();
    expect(
      await readMacArchitecture(answering(Promise.reject(new Error('denied'))))
    ).toBeUndefined();
  });
});

const ALL: DesktopPlatform[] = ['macos', 'macos-intel', 'linux'];

describe('desktopInstallers', () => {
  it('offers nothing that is not published', () => {
    expect(
      desktopInstallers({
        system: 'macos',
        architecture: 'x86',
        published: ['macos', 'linux'],
      })
    ).toEqual(['macos', 'linux']);
    expect(
      desktopInstallers({
        system: 'linux',
        architecture: undefined,
        published: ['macos'],
      })
    ).toEqual(['macos']);
  });

  it('leads with the Mac architecture the browser reports, else Apple silicon', () => {
    expect(
      desktopInstallers({
        system: 'macos',
        architecture: 'x86',
        published: ALL,
      })
    ).toEqual(['macos-intel', 'macos', 'linux']);
    expect(
      desktopInstallers({
        system: 'macos',
        architecture: 'arm',
        published: ALL,
      })
    ).toEqual(['macos', 'macos-intel', 'linux']);
    expect(
      desktopInstallers({
        system: undefined,
        architecture: undefined,
        published: ALL,
      })
    ).toEqual(['macos', 'macos-intel', 'linux']);
  });

  it('keeps both Mac installers together after Linux on Linux', () => {
    expect(
      desktopInstallers({
        system: 'linux',
        architecture: undefined,
        published: ALL,
      })
    ).toEqual(['linux', 'macos', 'macos-intel']);
  });
});
