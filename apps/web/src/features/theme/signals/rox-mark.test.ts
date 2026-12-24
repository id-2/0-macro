import { roxPalettes } from '@core/rox-activity/palettes';
import { afterEach, expect, test } from 'vitest';
import {
  roxMarkChoice,
  roxMarkPreferences,
  setRoxMarkChoice,
} from './rox-mark';
import {
  currentThemeId,
  liveThemeMode,
  setCurrentThemeId,
  setLiveThemeMode,
} from './themeSignals';

const theme = currentThemeId();
const mode = liveThemeMode();
const choice = roxMarkChoice();
afterEach(() => {
  setCurrentThemeId(theme);
  setLiveThemeMode(mode);
  setRoxMarkChoice(choice);
});

test('auto follows the live color scheme and uses white marks on the blue contrast theme', () => {
  setRoxMarkChoice({ palette: 'auto', x: 'auto', motion: 'hover' });
  setCurrentThemeId('custom');
  setLiveThemeMode('light');
  expect(roxMarkPreferences()).toEqual({ palette: 8, motion: 'hover', x: 19 });
  setLiveThemeMode('dark');
  expect(roxMarkPreferences()).toEqual({ palette: 1, motion: 'hover', x: 86 });
  for (const variant of ['dark', 'light']) {
    setCurrentThemeId(`rox-contrast-blue-yellow-${variant}`);
    const palette = roxPalettes[roxMarkPreferences().palette];
    expect(palette.name).toBe('Northwest');
    expect(palette.accent).toBe('#FFFFFF');
  }
});

test('palette, X and motion overrides remain independent when the theme changes', () => {
  setRoxMarkChoice({ palette: 'Meter', x: 117, motion: 'loop' });
  setCurrentThemeId('Lapis');
  expect(roxMarkPreferences()).toEqual({ palette: 4, motion: 'loop', x: 117 });
  setRoxMarkChoice((prev) => ({ ...prev, x: 'auto' }));
  expect(roxMarkPreferences().x).toBe(113);
  setRoxMarkChoice((prev) => ({ ...prev, palette: 'auto' }));
  expect(roxMarkPreferences()).toEqual({ palette: 6, motion: 'loop', x: 117 });
});
