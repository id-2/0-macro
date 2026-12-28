import { beforeEach, expect, it, vi } from 'vitest';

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

it('starts a new browser in the neutral light theme, following the device', async () => {
  const start = {
    theme: 'Macro Light',
    mode: 'system',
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
    mode: 'system',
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

it('keeps a dark theme pinned before the mode setting existed', async () => {
  localStorage.setItem('macro-selected-theme', '"Ember"');
  localStorage.setItem('macro-theme-should-match-system', 'false');
  expect((await load()).mode).toBe('dark');
});

it("follows the owner's light theme on a new browser until the person picks one", async () => {
  await load();
  localStorage.setItem(
    'rox-global-defaults',
    JSON.stringify({ lightTheme: 'Paper' })
  );
  expect((await load()).theme).toBe('Paper');
  localStorage.setItem('rox-light-mode-theme', '"Rox Sky"');
  expect((await load()).theme).toBe('Rox Sky');
});
