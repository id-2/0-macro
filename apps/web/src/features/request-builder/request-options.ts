/**
 * Request options: the extra instructions and answer format a person adds to
 * one chat message from the composer's Options panel.
 *
 * They travel as text appended to the prompt. Only the composer's existing
 * "Think harder" choice becomes a typed turn option; the harness accepts no
 * other per-turn field. Text options ask the model for something; they do not
 * enforce anything.
 */

import type { InputAttachmentData } from '@channel/Input/types';
import type { PromptTurnOptions } from '@service-agent-harness/generated/schemas';
import type { LibrarySelection } from './core/feedback';
import type { RequestTemplateId } from './core/templates';

export const REQUEST_OUTPUT_FORMATS = [
  'text',
  'table',
  'json',
  'report',
] as const;

export type RequestOutputFormat = (typeof REQUEST_OUTPUT_FORMATS)[number];

export type RequestOptionsLanguage = 'en' | 'ru';

export interface RequestOptions {
  /** Free-form instructions appended after the message. */
  instructions: string;
  /** Local start of the last library addition. It is never sent. */
  libraryStart?: number;
  /** Local metadata for the unedited addition. Never part of the wire action. */
  selection?: LibrarySelection;
  /** How the answer should be shaped; `text` adds nothing. */
  format: RequestOutputFormat;
  /** Keep these options for this chat's next messages instead of one send. */
  keep: boolean;
  /** The built-in template last picked; it is never sent. */
  template: RequestTemplateId | null;
}

export const EMPTY_REQUEST_OPTIONS: RequestOptions = {
  instructions: '',
  format: 'text',
  keep: false,
  template: null,
};

export interface CompiledRequest {
  prompt: string;
  attachments: InputAttachmentData[];
  turnOptions?: PromptTurnOptions;
}

/** Options that change what is sent. `keep` or `template` alone change nothing. */
export function hasRequestOptions(options: RequestOptions): boolean {
  return options.instructions.trim().length > 0 || options.format !== 'text';
}

const FORMAT_LINES: Record<
  RequestOptionsLanguage,
  Record<Exclude<RequestOutputFormat, 'text'>, string>
> = {
  en: {
    table: 'Answer format: a Markdown table.',
    json: 'Answer format: valid JSON only, with no text around it.',
    report:
      'Answer format: a structured report with headings and a short summary.',
  },
  ru: {
    table: 'Формат ответа: таблица в Markdown.',
    json: 'Формат ответа: только корректный JSON, без текста вокруг.',
    report:
      'Формат ответа: структурированный отчёт с заголовками и кратким итогом.',
  },
};

const INSTRUCTIONS_HEADING: Record<RequestOptionsLanguage, string> = {
  en: 'Additional instructions:',
  ru: 'Дополнительные инструкции:',
};

/** The text the options append to a message, or '' when they add nothing. */
export function requestOptionsBlock(
  options: RequestOptions,
  language: RequestOptionsLanguage
): string {
  const lines: string[] = [];
  const instructions = options.instructions.trim();
  if (instructions)
    lines.push(`${INSTRUCTIONS_HEADING[language]}\n${instructions}`);
  if (options.format !== 'text')
    lines.push(FORMAT_LINES[language][options.format]);
  return lines.join('\n\n');
}

/**
 * The message the composer sends for a prompt, its attachments, and the
 * options. With no options and no extra effort it returns the input as-is,
 * so an ordinary send is unchanged.
 *
 * A prompt that already contains the options' text is not given it twice:
 * a failed send puts the compiled message (and any review notes sent after
 * it) back in the box, and options kept for the next messages would
 * otherwise repeat on the retry.
 */
export function compileRequestOptions(
  options: RequestOptions,
  input: {
    prompt: string;
    attachments: InputAttachmentData[];
    highEffort?: boolean;
    language: RequestOptionsLanguage;
  }
): CompiledRequest {
  const block = requestOptionsBlock(options, input.language);
  const prompt =
    !block || input.prompt.includes(block)
      ? input.prompt
      : input.prompt
        ? `${input.prompt}\n\n${block}`
        : block;
  return {
    prompt,
    attachments: input.attachments,
    ...(input.highEffort
      ? { turnOptions: { reasoningEffort: 'high' as const } }
      : {}),
  };
}
