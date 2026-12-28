import { describe, expect, it } from 'vitest';
import {
  compileRequestOptions,
  EMPTY_REQUEST_OPTIONS,
  type RequestOptions,
} from '../request-options';
import { appendRequestCards, cardText, requestPack } from './request-library';
import library from './request-library.json';
import { matchRequest } from './request-routing';
import cases from './routing-cases.json';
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

describe('request library', () => {
  it.each(cases)(
    'matches the intended workflow or abstains for $query',
    ({ query, expected }) => {
      expect(matchRequest(query)[0]?.id ?? null).toBe(expected);
    }
  );

  it('retains competing matches without treating PRD as a pull request', () => {
    expect(matchRequest('Подготовь PRD').map((item) => item.id)).toEqual([
      'W006',
    ]);
    expect(
      matchRequest('Сравни стоимость запроса и время до первого токена').map(
        (item) => item.id
      )
    ).toEqual(expect.arrayContaining(['W017', 'W018']));
  });

  it('offers five roles without missing links or example values', () => {
    const reachable = new Set<string>();
    for (const workflow of library.workflows) {
      const pack = requestPack(
        workflow.id,
        workflow.id === 'W007' ? 'Create a PR' : ''
      );
      if (!pack) throw new Error(workflow.id);
      for (const [role, cards] of Object.entries(pack)) {
        expect(cards.length).toBeGreaterThan(0);
        for (const card of cards) {
          expect(card.id[0]).toBe(role[0].toUpperCase());
          expect(cardText(card, {})).not.toMatch(/\{\{\w+\}\}/);
          reachable.add(card.id);
        }
      }
    }
    expect([...reachable].sort()).toEqual(
      library.cards.map((card) => card.id).sort()
    );
  });

  it('distinguishes reviewing an existing change from preparing a new one', () => {
    const review = requestPack('W007', 'Review PR #42');
    const create = requestPack('W007', 'Open a PR');
    expect(review?.prompt[0].id).toBe('P029');
    expect(create?.prompt[0].id).toBe('P038');
    expect(requestPack('W007', 'Проверь тесты и открой PR')?.prompt[0].id).toBe(
      'P038'
    );
    for (const query of [
      'Review PR #42 for merge conflicts',
      'Проверь PR на конфликты слияния',
      'Review the release notes in this PR',
    ]) {
      const pack = requestPack('W007', query);
      expect(pack?.prompt[0].id).toBe('P029');
      expect(pack?.workflow[0].text).toEqual(review?.workflow[0].text);
    }
    expect(requestPack('W007', 'Исправь конфликт слияния')?.prompt[0].id).toBe(
      'P036'
    );
    const ci = requestPack('W007', 'Check CI');
    expect(ci?.prompt[0].id).toBe('P133');
    expect(ci?.workflow[0].text).not.toEqual(create?.workflow[0].text);
    expect(review?.workflow[0].text).not.toEqual(create?.workflow[0].text);
  });

  it('appends only the chosen roles, preserves variables literally and does not duplicate them on retry', () => {
    const pack = requestPack('W013', 'Route customer support tickets');
    if (!pack) throw new Error('No support workflow');
    const selected = { prompt: pack.prompt[0], metric: pack.metric[0] };
    const fields = {
      taxonomy_version: 'v4',
      ticket_text: '$& {{taxonomy_version}}',
    };
    const before = 'Keep my notes.\n';
    const instructions = appendRequestCards(before, selected, fields);
    expect(instructions.startsWith(before)).toBe(true);
    expect(instructions).toContain(fields.ticket_text);
    expect(instructions).toContain(pack.metric[0].text);
    expect(instructions).not.toContain(pack.rule[0].text);
    expect(appendRequestCards(instructions, selected, fields)).toBe(
      instructions
    );
    const configured = options({ instructions, format: 'json', keep: true });
    const input = {
      prompt: 'Route tickets',
      attachments: [],
      highEffort: true,
      language: 'en' as const,
    };
    const compiled = compileRequestOptions(configured, input);
    expect(
      compileRequestOptions(configured, { ...input, prompt: compiled.prompt })
    ).toEqual(compiled);
  });
});
