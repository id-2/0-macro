import { formatLocale, t } from '@app/lib/i18n';

// Cursor now mints `grok_` keys; the `crsr_` keys minted before that still work.
const CURSOR_KEY_PREFIXES = ['grok_', 'crsr_'];

/** The prefix of the keys Cursor mints today. */
export const CURSOR_KEY_PREFIX = CURSOR_KEY_PREFIXES[0];

export function cursorKeyFormatError(): string {
  return t('settingsMachines.cursorKeyFormat', {
    prefixes: new Intl.ListFormat(formatLocale(), {
      type: 'disjunction',
    }).format(CURSOR_KEY_PREFIXES),
  });
}

export function isCursorApiKey(key: string): boolean {
  return CURSOR_KEY_PREFIXES.some((prefix) => key.startsWith(prefix));
}
