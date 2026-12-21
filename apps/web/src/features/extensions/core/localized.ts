import type { LocalizedText } from './types';

/** The text in `language` when the package ships it, else English. */
export function pickText(text: LocalizedText, language: string): string {
  return text[language] ?? text.en;
}

/** Lower-cased text in every language a package ships, for local matching. */
export function allTexts(text: LocalizedText): string[] {
  return Object.values(text).flatMap((value) =>
    value ? [value.toLocaleLowerCase()] : []
  );
}
