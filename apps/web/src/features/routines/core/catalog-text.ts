import { interfaceLanguage, t } from '@app/lib/i18n';
import type { RoutineTemplate } from './routine-templates';

/**
 * A catalog routine in the interface's language. The scheduler sends its
 * catalog in English; a routine or a part this app has no text for keeps the
 * scheduler's words.
 */
export function localizeCatalogEntry(entry: RoutineTemplate): RoutineTemplate {
  if (interfaceLanguage() === 'en') return entry;
  const text = (part: string, fallback: string) => {
    const key = `routineCatalog.${entry.key}_${part}`;
    // A key without a text comes back as it is.
    const found: string = t(key as 'routineCatalog.inbox_title');
    return found === key ? fallback : found;
  };
  const code = entry.code;
  return {
    ...entry,
    title: text('title', entry.title),
    description: text('description', entry.description),
    action: text('action', entry.action),
    instructions: text('instructions', entry.instructions),
    ...(code?.type === 'code'
      ? {
          code: {
            ...code,
            title: text('stepTitle', code.title),
            summary: text('stepSummary', code.summary ?? ''),
            ...(code.sentence
              ? { sentence: text('stepSentence', code.sentence) }
              : {}),
            knobs: code.knobs?.map((knob) => ({
              ...knob,
              label: text(`knob_${knob.name}`, knob.label),
            })),
          },
        }
      : {}),
  };
}
