import { describe, expect, it } from 'vitest';
import {
  compileRequestOptions,
  EMPTY_REQUEST_OPTIONS,
  type RequestOptions,
} from '../request-options';
import {
  applyRequestTemplate,
  REQUEST_TEMPLATES,
  type RequestTemplate,
  requestTemplate,
} from './templates';

const template = (id: RequestTemplate['id']) => {
  const found = requestTemplate(id);
  if (!found) throw new Error(`missing template ${id}`);
  return found;
};

const options = (patch: Partial<RequestOptions>): RequestOptions => ({
  ...EMPTY_REQUEST_OPTIONS,
  ...patch,
});

function deepFrozen(value: unknown): boolean {
  if (value === null || typeof value !== 'object') return true;
  return Object.isFrozen(value) && Object.values(value).every(deepFrozen);
}

describe('REQUEST_TEMPLATES', () => {
  it('holds exactly the four starting templates', () => {
    expect(REQUEST_TEMPLATES.map((t) => t.id)).toEqual([
      'compare-options',
      'analyze-document',
      'extract-data',
      'review-changes',
    ]);
  });

  it('is plain frozen configuration that nothing can write user content into', () => {
    expect(deepFrozen(REQUEST_TEMPLATES)).toBe(true);
    // Plain data only: no functions, getters or other runtime state.
    expect(JSON.parse(JSON.stringify(REQUEST_TEMPLATES))).toEqual(
      REQUEST_TEMPLATES
    );
  });

  it.each(
    REQUEST_TEMPLATES.flatMap((t) =>
      (['en', 'ru'] as const).map((language) => [t.id, language] as const)
    )
  )('compiles %s (%s) into a prompt with its instructions', (id, language) => {
    const { apply } = applyRequestTemplate(
      EMPTY_REQUEST_OPTIONS,
      template(id),
      language
    );
    const prompt = compileRequestOptions(options(apply), {
      prompt: 'Look at the attached files',
      attachments: [],
      language,
    }).prompt;
    expect(prompt.startsWith('Look at the attached files\n\n')).toBe(true);
    expect(prompt).toContain(template(id).defaults.instructions[language]);
  });
});

describe('applyRequestTemplate', () => {
  it('fills empty options without asking', () => {
    expect(
      applyRequestTemplate(
        EMPTY_REQUEST_OPTIONS,
        template('compare-options'),
        'ru'
      )
    ).toEqual({
      apply: {
        template: 'compare-options',
        instructions:
          'Сравни приложенные варианты по существенным критериям. Дай таблицу и рекомендацию с обоснованием.',
        format: 'table',
      },
      confirm: {},
    });
  });

  it('replaces another template’s untouched text, even in the other language', () => {
    const picked = options({
      template: 'compare-options',
      instructions: template('compare-options').defaults.instructions.en,
      format: 'table',
    });
    expect(
      applyRequestTemplate(picked, template('review-changes'), 'ru')
    ).toEqual({
      apply: {
        template: 'review-changes',
        instructions: template('review-changes').defaults.instructions.ru,
        format: 'report',
      },
      confirm: {},
    });
  });

  it('asks before replacing instructions the person wrote or changed', () => {
    const edited = options({
      template: 'compare-options',
      instructions: 'Compare only on price',
      format: 'table',
    });
    expect(
      applyRequestTemplate(edited, template('analyze-document'), 'en')
    ).toEqual({
      apply: { template: 'analyze-document', format: 'report' },
      confirm: {
        instructions: template('analyze-document').defaults.instructions.en,
      },
    });
  });

  it('asks before replacing an answer format chosen by hand', () => {
    expect(
      applyRequestTemplate(
        options({ format: 'json' }),
        template('extract-data'),
        'en'
      )
    ).toEqual({
      apply: {
        template: 'extract-data',
        instructions: template('extract-data').defaults.instructions.en,
      },
      confirm: { format: 'text' },
    });
  });
});
