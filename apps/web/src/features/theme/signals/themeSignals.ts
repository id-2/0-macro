import { globalDefaults } from '@app/signal/global-defaults';
import { makePersisted } from '@solid-primitives/storage';
import { createMemo, createRoot, createSignal } from 'solid-js';
import {
  DEFAULT_DARK_THEME,
  DEFAULT_LIGHT_THEME,
  DEFAULT_THEMES,
  NEUTRAL_LIGHT_THEME,
  ROX_EXTENDED_THEMES,
} from '../constants';
import type {
  ThemeColorTokens,
  ThemeV0,
  ThemeV1,
  ThemeV3,
} from '../types/themeTypes';
import { hasNoThemeSettings } from '../utils/firstVisit';
import { resolveThemeColors } from '../utils/resolvedThemeColors';
import { normalizeThemeColorTokens } from '../utils/themeColorTokens';
import {
  convertThemev0v1,
  convertThemev1v2,
  convertThemev2v3,
} from '../utils/themeMigrations';
import { isThemeV2, isThemeV3 } from '../utils/themeValidation';

// Read before the signals below: creating and applying them writes these keys.
const firstVisit = hasNoThemeSettings(
  typeof localStorage === 'undefined' ? undefined : localStorage
);

export const [isThemeSaved, setIsThemeSaved] = createSignal<boolean>(true);

/** Resolved semantic colors used by index.html before the app loads. */
export const [htmlColor, setHtmlColor] = makePersisted(
  createSignal<{
    color: string;
    panel?: string;
    ink?: string;
    muted?: string;
    input?: string;
    /** CSS colors of the theme's backdrop gradient, when it has one. */
    backdropTop?: string;
    backdropBottom?: string;
  }>({ color: '' }),
  { name: 'html-color-theme' }
);

export const [userThemes, setUserThemes] = makePersisted(
  createSignal<ThemeV3[]>([]),
  { name: 'macro-user-themes' }
);
setUserThemes(
  (userThemes() as unknown[]).flatMap((theme) => {
    if (isThemeV3(theme)) {
      return [
        {
          ...theme,
          colorTokens: normalizeThemeColorTokens(theme.colorTokens, theme.mode),
        },
      ];
    }
    if (isThemeV2(theme)) return [convertThemev2v3(theme)];
    if (typeof theme !== 'object' || theme === null) return [];

    const version = (theme as { version?: unknown }).version;
    if (version === 1) {
      return [convertThemev2v3(convertThemev1v2(theme as ThemeV1))];
    }
    if (version === undefined || version === 0) {
      return [
        convertThemev2v3(convertThemev1v2(convertThemev0v1(theme as ThemeV0))),
      ];
    }
    return [];
  })
);

export const [currentThemeId, setCurrentThemeId] = makePersisted(
  createSignal<string>(DEFAULT_DARK_THEME),
  { name: 'macro-selected-theme' }
);

export const themes = createRoot(() =>
  createMemo<ThemeV3[]>(() => [
    ...DEFAULT_THEMES,
    ...ROX_EXTENDED_THEMES,
    ...userThemes(),
  ])
);

/** VNext colors currently rendered and edited in the document. */
export const [themeColorTokens, setThemeColorTokens] =
  createSignal<ThemeColorTokens>({});

/** Intrinsic mode of the currently rendered theme. */
export const [liveThemeMode, setLiveThemeMode] = createSignal<'light' | 'dark'>(
  'dark'
);

/** Shared concrete colors for integrations which cannot inherit CSS tokens. */
export const resolvedThemeColors = createRoot(() =>
  createMemo(() => resolveThemeColors(themeColorTokens(), liveThemeMode()))
);

/** Icons outside the app follow committed colors, not transient previews. */
export const [committedThemeAccent, setCommittedThemeAccent] = createSignal(
  'oklch(0.7 0.12 250deg)'
);

// Per-mode theme preferences, persisted to localStorage. The active one is
// applied by systemThemeEffect / resolveActiveThemeId (themeUtils.ts): the light
// theme when themeMode is 'light' (or 'system' + OS light), the dark theme when
// 'dark' (or 'system' + OS dark). Null until the person picks one: they then
// follow the platform owner's theme for the mode, or the built-in one.
const [ownLightTheme, setLightModeTheme] = makePersisted(
  createSignal<string | null>(null),
  { name: 'rox-light-mode-theme' }
);
const [ownDarkTheme, setDarkModeTheme] = makePersisted(
  createSignal<string | null>(null),
  { name: 'rox-dark-mode-theme' }
);

export { setDarkModeTheme, setLightModeTheme };

/** The built-in light theme this browser started with. Apart from the person's
 *  own pick, so the platform owner's theme still reaches people who made none. */
const [builtInLightTheme, setBuiltInLightTheme] = makePersisted(
  createSignal<string>(NEUTRAL_LIGHT_THEME),
  { name: 'rox-built-in-light-theme' }
);

const startingTheme = (
  mode: ThemeV3['mode'],
  ownerChoice: string | null | undefined,
  builtIn: string
) =>
  themes().find((theme) => theme.id === ownerChoice && theme.mode === mode)
    ?.id ?? builtIn;

export const lightModeTheme = () =>
  ownLightTheme() ??
  startingTheme('light', globalDefaults().lightTheme, builtInLightTheme());

export const darkModeTheme = () =>
  ownDarkTheme() ??
  startingTheme('dark', globalDefaults().darkTheme, DEFAULT_DARK_THEME);

/** The "Active theme" mode: pin a fixed light or dark theme, or follow the OS
 *  ('system'). Drives which per-mode theme (lightModeTheme/darkModeTheme) is
 *  live — see resolveActiveThemeId / systemThemeEffect in themeUtils. */
export type ThemeMode = 'light' | 'dark' | 'system';

/** Fallback for the initial themeMode, migrating the pre-"Active theme" setting
 *  (`macro-theme-should-match-system`) so returning users keep their appearance:
 *  auto-detect on → 'system'; auto-detect off (a pinned theme) → the fixed
 *  light/dark mode matching the previously-selected theme. Only used until the
 *  new `macro-theme-mode` key is written. */
function initialThemeMode(): ThemeMode {
  if (typeof localStorage === 'undefined') {
    return 'system';
  }
  const legacy = localStorage.getItem('macro-theme-should-match-system');
  // New/already-migrated users, and anyone who had auto-detect on: follow the OS.
  if (legacy !== 'false') {
    return 'system';
  }
  // Auto-detect was off: pin to the mode matching the previously-selected theme
  // based on the explicit mode stored by V3.
  const pinned = themes().find((theme) => theme.id === currentThemeId());
  if (!pinned) {
    return 'system';
  }
  return pinned.mode;
}

export const [themeMode, setThemeMode] = makePersisted(
  createSignal<ThemeMode>(initialThemeMode()),
  { name: 'macro-theme-mode' }
);

// A new person starts in the light-blue theme whatever the OS prefers. Stored at
// once, because the next visit no longer counts as the first.
if (firstVisit) {
  setBuiltInLightTheme(DEFAULT_LIGHT_THEME);
  setThemeMode('light');
}

const supportsMatchMedia =
  typeof window !== 'undefined' && typeof window.matchMedia === 'function';

// Tracks the OS color scheme so the active theme can follow it when themeMode is
// 'system'.
export const [systemMode, setSystemMode] = createSignal<'dark' | 'light'>(
  supportsMatchMedia &&
    window.matchMedia('(prefers-color-scheme: dark)').matches
    ? 'dark'
    : 'light'
);

if (supportsMatchMedia) {
  const darkModeQuery = window.matchMedia('(prefers-color-scheme: dark)');
  darkModeQuery.addEventListener('change', (e: MediaQueryListEvent) => {
    setSystemMode(e.matches ? 'dark' : 'light');
  });
}

// Theme-list filters: whether light and/or dark themes are shown in the list.
export const [showLightThemes, setShowLightThemes] = makePersisted(
  createSignal<boolean>(true),
  { name: 'macro-show-light-themes' }
);
export const [showDarkThemes, setShowDarkThemes] = makePersisted(
  createSignal<boolean>(true),
  { name: 'macro-show-dark-themes' }
);

export const [themeDepth, setThemeDepth] = createSignal<number>(0.15);
