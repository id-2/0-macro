/** Everything the app has ever stored about the theme. Opening the app once
 *  writes the first two, so a browser with none of them has not run it. */
const THEME_STORAGE_KEYS = [
  'html-color-theme',
  'macro-selected-theme',
  'macro-user-themes',
  'macro-theme-mode',
  'macro-theme-should-match-system',
  'rox-light-mode-theme',
  'rox-dark-mode-theme',
] as const;

/** Whether this browser has no theme settings yet, so the current defaults
 *  apply. Anyone else keeps the defaults they already see. */
export function hasNoThemeSettings(
  storage: Pick<Storage, 'getItem'> | undefined
): boolean {
  return THEME_STORAGE_KEYS.every((key) => !storage?.getItem(key));
}
