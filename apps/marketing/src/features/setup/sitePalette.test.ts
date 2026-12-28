import { readFileSync } from 'node:fs';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  applyPalette,
  choosePalette,
  LIGHT_PATHS,
  preferredPalette,
  SITE_PALETTE_STORAGE_KEY,
  sitePalette,
} from './sitePalette';

const ROUTES = ['/', '/email', '/start', '/docs/switch-to-macro'];

describe('website palette policy', () => {
  beforeEach(() => {
    document.head.innerHTML = '<meta name="theme-color" content="#000000">';
    delete document.documentElement.dataset.palette;
    localStorage.clear();
    history.replaceState(null, '', '/');
    // The OS asks for dark throughout: the site must not follow it.
    vi.stubGlobal(
      'matchMedia',
      vi.fn((query: string) => ({
        matches: query.includes('dark'),
        addEventListener: vi.fn(),
        removeEventListener: vi.fn(),
      }))
    );
  });
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it.each(ROUTES)('applies a stored dark choice on %s', (path) => {
    history.replaceState(null, '', path);
    localStorage.setItem(SITE_PALETTE_STORAGE_KEY, 'dark');
    expect(preferredPalette()).toBe('dark');
    applyPalette(preferredPalette());
    expect(document.documentElement.dataset.palette).toBeUndefined();
    expect(document.documentElement.dataset.themeLight).toBe('false');
    expect(document.documentElement.style.colorScheme).toBe('dark');
    expect(
      document
        .querySelector('meta[name="theme-color"]')
        ?.getAttribute('content')
    ).toBe('#000000');
  });

  it.each(ROUTES)('stays light on %s until the visitor chooses', (path) => {
    history.replaceState(null, '', path);
    expect(preferredPalette()).toBe('cream');
    applyPalette(preferredPalette());
    expect(document.documentElement.dataset.palette).toBe('cream');
    expect(document.documentElement.dataset.themeLight).toBe('true');
    expect(document.documentElement.style.colorScheme).toBe('light');
    expect(document.documentElement.hasAttribute('data-homepage')).toBe(
      path === '/'
    );
    expect(
      document
        .querySelector('meta[name="theme-color"]')
        ?.getAttribute('content')
    ).toBe('#ffffff');
    expect(sitePalette()).toBe('cream');
  });

  it('lets ?theme= pin a palette over the stored choice', () => {
    localStorage.setItem(SITE_PALETTE_STORAGE_KEY, 'cream');
    history.replaceState(null, '', '/email?theme=dark');
    expect(preferredPalette()).toBe('dark');
    history.replaceState(null, '', '/email?theme=cream');
    localStorage.setItem(SITE_PALETTE_STORAGE_KEY, 'dark');
    expect(preferredPalette()).toBe('cream');
  });

  it.each([
    '/changelog',
    '/directory',
    '/directory/',
    '/plugins',
    '/plugins/acme-one',
  ])('keeps %s light whatever the visitor chose', (path) => {
    localStorage.setItem(SITE_PALETTE_STORAGE_KEY, 'dark');
    history.replaceState(null, '', `${path}?theme=dark`);
    expect(preferredPalette()).toBe('cream');
    // The router knows the next page before the address changes.
    expect(preferredPalette('/pricing')).toBe('dark');
    expect(preferredPalette(`${path}x/y/z`)).toBe('dark');
  });

  it('ignores a stored value that is not a palette', () => {
    localStorage.setItem(SITE_PALETTE_STORAGE_KEY, 'sepia');
    expect(preferredPalette()).toBe('cream');
  });

  it('remembers a choice, drops the pin, and applies it at once', () => {
    history.replaceState(null, '', '/pricing?theme=dark&plan=pro');
    choosePalette('cream');
    expect(localStorage.getItem(SITE_PALETTE_STORAGE_KEY)).toBe('cream');
    expect(location.search).toBe('?plan=pro');
    expect(document.documentElement.dataset.palette).toBe('cream');
    expect(preferredPalette()).toBe('cream');

    choosePalette('dark');
    expect(localStorage.getItem(SITE_PALETTE_STORAGE_KEY)).toBe('dark');
    expect(document.documentElement.dataset.palette).toBeUndefined();
    expect(sitePalette()).toBe('dark');
  });

  it('still switches when storage is blocked', () => {
    const setItem = vi
      .spyOn(Storage.prototype, 'setItem')
      .mockImplementation(() => {
        throw new DOMException('blocked', 'SecurityError');
      });
    choosePalette('cream');
    expect(document.documentElement.dataset.palette).toBe('cream');
    setItem.mockRestore();
  });

  it('paints the same pages light before the app starts', () => {
    expect(readFileSync('index.html', 'utf8')).toContain(
      `if (${LIGHT_PATHS}.test(location.pathname)) theme = 'cream';`
    );
  });

  // The inline scripts run before any stylesheet or module, so they carry
  // their own copy of the policy. It must agree with preferredPalette().
  describe.each(['index.html', 'start.html'])('%s first paint', (entry) => {
    const script = readFileSync(entry, 'utf8').match(
      /<script>\s*\/\/ First-paint palette[\s\S]*?<\/script>/
    )?.[0];

    it.each([
      ['/', undefined, 'cream'],
      ['/email', undefined, 'cream'],
      ['/', 'dark', 'dark'],
      ['/email', 'dark', 'dark'],
      ['/start?theme=dark', undefined, 'dark'],
      ['/start?theme=cream', 'dark', 'cream'],
      ['/email?theme=dark', 'cream', 'dark'],
      ['/email', 'sepia', 'cream'],
    ] as const)('paints %s with %s stored as %s', (url, stored, expected) => {
      expect(script).toBeDefined();
      // Both documents ship with the light palette on <html>.
      expect(readFileSync(entry, 'utf8')).toMatch(
        /<html [^>]*data-palette="cream" data-theme-light="true"/
      );
      document.documentElement.dataset.palette = 'cream';
      history.replaceState(null, '', url);
      if (stored) localStorage.setItem(SITE_PALETTE_STORAGE_KEY, stored);
      expect(preferredPalette()).toBe(expected);

      new Function(
        'location',
        'document',
        'localStorage',
        'matchMedia',
        script!.replace(/<\/?script>/g, '')
      )(location, document, localStorage, matchMedia);
      const light = expected === 'cream';
      expect(document.documentElement.dataset.themeLight).toBe(String(light));
      expect(document.documentElement.style.colorScheme).toBe(
        light ? 'light' : 'dark'
      );
      expect(document.documentElement.dataset.palette).toBe(
        light ? 'cream' : undefined
      );
      expect(
        document
          .querySelector('meta[name="theme-color"]')
          ?.getAttribute('content')
      ).toBe(light ? '#ffffff' : '#000000');
    });

    it('reads the same storage key as the app', () => {
      expect(script).toContain(`'${SITE_PALETTE_STORAGE_KEY}'`);
    });
  });
});
