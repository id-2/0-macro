/**
 * Built-in request templates: starting instructions, an answer format and the
 * kinds of context that suit them, for the composer's Options panel.
 *
 * The registry is static configuration. It holds no user content; picking a
 * template copies its text into the message's options, where the person can
 * edit it like anything they typed. The wording asks for a result and does
 * not promise what the agent cannot guarantee.
 */

import type {
  RequestOptions,
  RequestOptionsLanguage,
  RequestOutputFormat,
} from '../request-options';

export const REQUEST_TEMPLATE_IDS = [
  'compare-options',
  'analyze-document',
  'extract-data',
  'review-changes',
] as const;

export type RequestTemplateId = (typeof REQUEST_TEMPLATE_IDS)[number];

/** Context a template works well with, shown as a hint in the panel. */
export type RequestContextHint =
  | 'document'
  | 'link'
  | 'pdf'
  | 'email'
  | 'code'
  | 'diff';

type Localized = Readonly<Record<RequestOptionsLanguage, string>>;

export interface RequestTemplate {
  readonly id: RequestTemplateId;
  readonly version: number;
  readonly title: Localized;
  readonly description: Localized;
  readonly defaults: {
    readonly instructions: Localized;
    readonly outputFormat: RequestOutputFormat;
    readonly contextHints: readonly RequestContextHint[];
  };
}

function freeze(template: RequestTemplate): RequestTemplate {
  Object.freeze(template.title);
  Object.freeze(template.description);
  Object.freeze(template.defaults.instructions);
  Object.freeze(template.defaults.contextHints);
  Object.freeze(template.defaults);
  return Object.freeze(template);
}

export const REQUEST_TEMPLATES: readonly RequestTemplate[] = Object.freeze([
  freeze({
    id: 'compare-options',
    version: 1,
    title: { en: 'Compare options', ru: 'Сравнить варианты' },
    description: {
      en: 'Documents or links → a table and a recommendation',
      ru: 'Документы или ссылки → таблица и рекомендация',
    },
    defaults: {
      instructions: {
        en: 'Compare the attached options on the criteria that matter. Return a table and a recommendation with reasons.',
        ru: 'Сравни приложенные варианты по существенным критериям. Дай таблицу и рекомендацию с обоснованием.',
      },
      outputFormat: 'table',
      contextHints: ['document', 'link'],
    },
  }),
  freeze({
    id: 'analyze-document',
    version: 1,
    title: { en: 'Analyse a document', ru: 'Разобрать документ' },
    description: {
      en: 'A PDF or document → conclusions, citing sections where possible',
      ru: 'PDF или документ → выводы со ссылками на разделы, где это возможно',
    },
    defaults: {
      instructions: {
        en: 'Analyse the document: key conclusions, citing the section or page where possible.',
        ru: 'Разбери документ: главные выводы, со ссылкой на раздел или страницу, где это возможно.',
      },
      outputFormat: 'report',
      contextHints: ['pdf', 'document'],
    },
  }),
  freeze({
    id: 'extract-data',
    version: 1,
    title: { en: 'Extract data', ru: 'Извлечь данные' },
    description: {
      en: 'An email or document → structured fields',
      ru: 'Письмо или документ → поля по списку',
    },
    defaults: {
      instructions: {
        en: "Extract fields from the email or document as 'field: value'; mark missing fields as not found.",
        ru: 'Извлеки из письма или документа поля в виде списка «поле: значение»; отсутствующие поля отметь как не найденные.',
      },
      outputFormat: 'text',
      contextHints: ['email', 'document'],
    },
  }),
  freeze({
    id: 'review-changes',
    version: 1,
    title: { en: 'Review changes', ru: 'Проверить изменения' },
    description: {
      en: 'Code or a diff → issues, consequences and recommendations',
      ru: 'Код или diff → проблемы, последствия и рекомендации',
    },
    defaults: {
      instructions: {
        en: 'Review the changes: list issues, their consequences and recommendations.',
        ru: 'Проверь изменения: найди проблемы, опиши последствия и дай рекомендации.',
      },
      outputFormat: 'report',
      contextHints: ['code', 'diff'],
    },
  }),
]);

export function isRequestTemplateId(
  value: unknown
): value is RequestTemplateId {
  return REQUEST_TEMPLATE_IDS.includes(value as RequestTemplateId);
}

export function requestTemplate(
  id: RequestTemplateId | null
): RequestTemplate | undefined {
  return id
    ? REQUEST_TEMPLATES.find((template) => template.id === id)
    : undefined;
}

/** The selected template while the instructions are still its own text. */
export function untouchedRequestTemplate(
  options: RequestOptions
): RequestTemplate | undefined {
  const template = requestTemplate(options.template);
  return template &&
    Object.values(template.defaults.instructions).includes(
      options.instructions.trim()
    )
    ? template
    : undefined;
}

/**
 * What picking a template changes. Fields the person has not edited (empty,
 * or still the selected template's text in either language) are filled
 * straight away in `apply`. Fields they changed are returned in `confirm`
 * instead, to be overwritten only once they agree.
 */
export function applyRequestTemplate(
  options: RequestOptions,
  template: RequestTemplate,
  language: RequestOptionsLanguage
): {
  apply: Partial<RequestOptions>;
  confirm: Partial<RequestOptions>;
} {
  const instructionsEdited =
    options.instructions.trim().length > 0 &&
    !untouchedRequestTemplate(options);
  const formatEdited =
    options.format !==
    (requestTemplate(options.template)?.defaults.outputFormat ?? 'text');

  const apply: Partial<RequestOptions> = { template: template.id };
  const confirm: Partial<RequestOptions> = {};
  const nextInstructions = template.defaults.instructions[language];
  const nextFormat = template.defaults.outputFormat;
  if (options.instructions !== nextInstructions)
    (instructionsEdited ? confirm : apply).instructions = nextInstructions;
  if (options.format !== nextFormat)
    (formatEdited ? confirm : apply).format = nextFormat;
  return { apply, confirm };
}
