import { substituteVariables } from '@core/util/prompt-variables';
import library from './request-library.json';
import { requestWords } from './request-routing';

export const LIBRARY_VERSION = library.version;
export const ROLES = [
  'prompt',
  'rule',
  'checklist',
  'workflow',
  'metric',
] as const;
export type LibraryRole = (typeof ROLES)[number];
export type LibraryCard = (typeof library.cards)[number];
export type RequestPack = Record<LibraryRole, LibraryCard[]>;

const CARDS = new Map(library.cards.map((card) => [card.id, card]));
const WORKFLOWS = new Map(library.workflows.map((w) => [w.id, w]));

export function libraryCard(id: string) {
  return CARDS.get(id);
}

// Prefer the relevant task inside a broad workflow (e.g. preparing a pull
// request and reviewing one call for different prompts).
const INTENTS: Record<string, RegExp> = {
  P018: /по тикету|по задаче из linear|implement issue/,
  P028: /перед коммит|before commit/,
  P036: /конфликт|merge conflict/,
  P039: /release notes/,
  P133: /check ci|проверь ci|проверить ci|статус ci|состояние ci|ci status/,
  P064: /поток данных|путь данных|data flow/,
  P021: /напиши тест|добавь тест|write tests|add tests/,
  P023: /покрыти|test coverage/,
  P043: /сборк|build fail|broken build/,
  P090: /readme/,
  P079: /комплект|корзин|shopping cart/,
  P117: /статус заказ|где мой заказ|order status|where is my order/,
  P119: /измен.*цен|предложи цен|price change|change prices/,
  P122: /к[еэ]ш|cache hit|caching/,
  C037: /статус заказ|где мой заказ|order status|where is my order/,
  C038: /к[еэ]ш|cache hit|caching/,
  M020: /полный цикл|end to end/,
};

// Topics (a ticket, release notes, merge conflicts) are not requests to
// change code. Only an explicit action can override an inspection.
function changePrompt(text: string) {
  const actions = text
    .split(/ (?:and|then|и|затем|потом) /)
    .map((part) =>
      part.replace(
        /^(?:(?:can you|could you|можешь|прошу|затем|then|please|пожалуйста) )+/,
        ''
      )
    );
  if (
    actions.some((part) =>
      /^(?:создай|подготовь|открой|сделай|create|open|prepare) (?:a |the )?(?:pr|pull request|merge request|пулл? ?реквест)(?: |$)/.test(
        part
      )
    )
  )
    return 'P038';
  if (
    actions.some((part) =>
      /^(?:(?:resolve|fix) (?:the )?(?:merge )?conflicts?|(?:разреши|устрани|исправь) конфликт\p{L}*)(?: |$)/u.test(
        part
      )
    )
  )
    return 'P036';
  if (
    actions.some((part) =>
      /^(?:implement|fix (?:the )?(?:issues?|bugs?|findings?)|реализуй|исправь|внеси правки)(?: |$)/.test(
        part
      )
    )
  )
    return 'P018';
}

export function requestPack(
  id: string,
  draft: string
): RequestPack | undefined {
  const workflow = WORKFLOWS.get(id);
  const process = CARDS.get(id);
  if (!workflow || !process) return;

  const words = requestWords(draft.slice(0, 4096));
  const text = words.join(' ');
  const change = id === 'W007' ? changePrompt(text) : undefined;
  const score = (card: LibraryCard) => {
    if (card.id === change) return 200;
    if (words.includes(card.id.toLowerCase())) return 100;
    if (INTENTS[card.id]?.test(text)) return 50;
    const title = requestWords(card.title).join(' ');
    if (title.length >= 5 && text.includes(title)) return 20;
    return 0;
  };

  const rank = (ids: string[]) =>
    ids
      .map(libraryCard)
      .filter((item): item is LibraryCard => item !== undefined)
      .sort((a, b) => score(b) - score(a));

  // Scope is determined before ranking. A conflicting topic or learned
  // preference must never turn an inspection into an implementation.
  const reviewPrompts = ['P029', 'P028', 'P060'];
  const inspecting = id === 'W007' && !change;
  const reviewingCI =
    inspecting && (INTENTS.P133.test(text) || words.includes('p133'));
  const reviewOnly =
    inspecting &&
    (reviewingCI ||
      /(?:^| )(?:review|check|inspect|how|does|should|как|почему|нужно ли|кодревью|ревью|проревью\p{L}*|провер\p{L}*|перед коммитом|before commit)(?: |$)/u.test(
        text
      ) ||
      !workflow.prompt.some(
        (id) =>
          !reviewPrompts.includes(id) &&
          (words.includes(id.toLowerCase()) || INTENTS[id]?.test(text))
      ));
  const prompt = rank(
    reviewOnly
      ? workflow.prompt.filter((id) =>
          reviewingCI ? id === 'P133' : reviewPrompts.includes(id)
        )
      : workflow.prompt
  );
  const reviewText = reviewingCI
    ? 'Проверить актуальность статуса → сопоставить проверки и ошибки → описать блокирующий сбой и способ проверки. Не запускать задания и не менять код.'
    : 'Сопоставить требования с изменениями → проверить риски и тесты → указать замечания со ссылками на строки → перечислить непроверенные сценарии. Не менять код и не публиковать комментарии.';
  const steps = reviewOnly
    ? { ...process, title: prompt[0].title, text: reviewText }
    : process;
  return {
    prompt,
    rule: rank(workflow.rule),
    // C005 requires a test run. A review only inspects existing evidence.
    checklist: rank(
      workflow.checklist.filter((id) => !reviewOnly || id !== 'C005')
    ),
    workflow: [steps],
    metric: rank(workflow.metric),
  };
}

const HEADINGS = {
  prompt: 'Задача',
  rule: 'Правило',
  checklist: 'Самопроверка',
  workflow: 'Порядок работы',
  metric: 'Критерий оценки',
};

export function cardText(card: LibraryCard, inputs: Record<string, string>) {
  const values: Record<string, string> = {};
  for (const field of card.fields) {
    values[field.key] =
      inputs[field.key]?.trim() || '«' + field.label + '» из запроса';
  }
  return substituteVariables(
    card.text.replace(/«(\{\{\w+\}\})»/g, '$1'),
    values
  ).rendered;
}

const SCOPE =
  'Приоритет у исходной задачи и требуемого формата ответа. Применяй только уместные шаги, не расширяй полномочия. При нехватке данных укажи пробелы. Не добавляй оценку в ответ с фиксированной схемой.';

// A stored offset is valid only for the unchanged appended suffix. Manual
// edits clear it in the shared draft, including edits from another composer.
export function beforeLibrary(instructions: string, offset?: number) {
  if (offset === undefined || offset < 0 || offset >= instructions.length)
    return;
  const tail = instructions.slice(offset);
  if (!tail.startsWith((offset ? '\n\n' : '') + SCOPE + '\n\n')) return;
  return instructions.slice(0, offset);
}

// Add only new sections. Do not interpolate the draft or mutate stored
// template defaults. Applying the same pack again is a no-op.
export function appendRequestCards(
  instructions: string,
  selected: Partial<Record<LibraryRole, LibraryCard>>,
  inputs: Record<string, string>
): string {
  const additions: string[] = [];
  for (const role of ROLES) {
    const card = selected[role];
    if (!card) continue;
    const section = HEADINGS[role] + '\n' + cardText(card, inputs);
    if (!instructions.includes(section)) additions.push(section);
  }
  if (!additions.length) return instructions;
  // Start each new reversible suffix with its own boundary, including
  // when the user has manually edited an earlier addition.
  additions.unshift(SCOPE);
  return [instructions, ...additions].filter(Boolean).join('\n\n');
}
