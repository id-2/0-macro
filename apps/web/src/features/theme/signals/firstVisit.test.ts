import { runInNewContext } from 'node:vm';
import { beforeEach, expect, it, vi } from 'vitest';
import indexHtml from '../../../../index.html?raw';

/** Run the actual pre-hydration script on a dark device. */
function boot(siteColorScheme?: 'light' | 'dark') {
  const page = new DOMParser().parseFromString(indexHtml, 'text/html');
  const script = page.getElementById('rox-theme-boot')?.textContent;
  if (!script) throw new Error('Missing theme bootstrap');
  const frameElement = siteColorScheme
    ? document.createElement('iframe')
    : null;
  if (siteColorScheme && frameElement) {
    frameElement.dataset.siteColorScheme = siteColorScheme;
  }
  runInNewContext(script, {
    document: page,
    window: { localStorage, frameElement },
    matchMedia: () => ({ matches: true }),
  });
  return page.documentElement.dataset;
}

/** A page load: the signals start from storage, then the app applies a theme,
 *  which stores it. */
async function load() {
  vi.resetModules();
  const signals = await import('./themeSignals');
  const mode = signals.themeMode();
  const theme =
    mode === 'dark' ? signals.darkModeTheme() : signals.lightModeTheme();
  signals.setCurrentThemeId(theme);
  return { theme, mode, light: signals.lightModeTheme() };
}

beforeEach(() => localStorage.clear());

it('starts with the built-in light theme when no mode is stored', async () => {
  const start = {
    theme: 'Macro Light',
    mode: 'light',
    light: 'Macro Light',
  };
  expect(await load()).toEqual(start);
  expect(await load()).toEqual(start);
});

it('keeps the look of someone who never opened the theme settings', async () => {
  // What the app stores by itself after one visit on a light OS.
  localStorage.setItem('macro-selected-theme', '"Macro Light"');
  localStorage.setItem('macro-user-themes', '[]');
  expect(await load()).toEqual({
    theme: 'Macro Light',
    mode: 'light',
    light: 'Macro Light',
  });
});

it('keeps chosen themes and a chosen mode', async () => {
  localStorage.setItem('macro-selected-theme', '"Void"');
  localStorage.setItem('macro-theme-mode', '"dark"');
  localStorage.setItem('rox-dark-mode-theme', '"Void"');
  localStorage.setItem('rox-light-mode-theme', '"Paper"');
  expect(await load()).toEqual({ theme: 'Void', mode: 'dark', light: 'Paper' });
});

it('starts in light mode without an explicit modern mode', async () => {
  localStorage.setItem('macro-selected-theme', '"Ember"');
  localStorage.setItem('macro-theme-should-match-system', 'false');
  expect((await load()).mode).toBe('light');
});

it("follows the owner's light theme on a new browser until the person picks one", async () => {
  expect(boot().themeLight).toBe('true');
  expect((await load()).theme).toBe('Macro Light');
  expect(localStorage.getItem('rox-light-mode-theme')).toBeNull();
  expect(localStorage.getItem('rox-built-in-light-theme')).toBe(
    '"Macro Light"'
  );
  localStorage.setItem(
    'rox-global-defaults',
    JSON.stringify({ lightTheme: 'Paper' })
  );
  boot();
  expect((await load()).theme).toBe('Paper');
  localStorage.setItem('rox-light-mode-theme', '"Rox Sky"');
  boot();
  expect((await load()).theme).toBe('Rox Sky');
});

it('migrates an old pinned dark theme once and keeps a later choice', async () => {
  localStorage.setItem('macro-selected-theme', '"Ember"');
  localStorage.setItem('macro-theme-should-match-system', 'false');
  localStorage.setItem('macro-theme-mode', '"dark"');
  localStorage.setItem('rox-light-mode-theme', '"Paper"');
  localStorage.setItem('rox-dark-mode-theme', '"Ember"');
  expect(boot().themeLight).toBe('true');
  expect(await load()).toEqual({
    theme: 'Macro Light',
    mode: 'light',
    light: 'Macro Light',
  });
  localStorage.setItem('macro-theme-mode', '"dark"');
  expect(boot().themeLight).toBe('false');
  expect((await load()).theme).toBe('Ember');
});

it('uses the host scheme in a dialog without changing the standalone choice', () => {
  const darkDialog = boot('dark');
  expect(darkDialog.siteColorScheme).toBe('dark');
  expect(darkDialog.themeLight).toBe('false');
  expect(boot().themeLight).toBe('true');
  localStorage.setItem('macro-theme-mode', '"dark"');
  const lightDialog = boot('light');
  expect(lightDialog.siteColorScheme).toBe('light');
  expect(lightDialog.themeLight).toBe('true');
  expect(boot().themeLight).toBe('false');
});
