import type { Language } from '@app/lib/i18n';
import type { RegisteredSkillSummary } from '@service-storage/skills';
import catchMeUpRu from './ru/catch-me-up.md?raw';
import codeAndDataAnalysisRu from './ru/code-and-data-analysis.md?raw';
import composeRoutinesRu from './ru/compose-routines.md?raw';
import configureAgentRu from './ru/configure-agent.md?raw';
import documentStructuringRu from './ru/document-structuring.md?raw';
import knowledgeBaseFilingRu from './ru/knowledge-base-filing.md?raw';
import meetingActionExtractionRu from './ru/meeting-action-extraction.md?raw';
import researchAndSynthesisRu from './ru/research-and-synthesis.md?raw';
import routineDraftingRu from './ru/routine-drafting.md?raw';
import whatIDidYesterdayRu from './ru/what-i-did-yesterday.md?raw';

/**
 * Translations of the skills Rox ships, for reading only. An agent always runs
 * the stored original, whose SHA-256 digest its bindings are pinned to, so a
 * translated body names the digest it was made from and is never shown for
 * another revision.
 */
type BuiltinSkillText = {
  title: string;
  description: string;
  body: {
    sourceSha256: string;
    markdown: string;
    /** `summary` retells a long original instead of translating every line. */
    coverage: 'full' | 'summary';
  };
};

const RU: Record<string, BuiltinSkillText> = {
  'research-and-synthesis': {
    title: 'Исследование и синтез',
    description:
      'Планирует поиск по нескольким источникам, перепроверяет первичные данные и готовит справку, по которой можно принять решение.',
    body: {
      sourceSha256:
        '87639f283ab2c323fcbe8682cd28174b6b9bc74795a187fc1d7b283ff634348b',
      markdown: researchAndSynthesisRu,
      coverage: 'full',
    },
  },
  'document-structuring': {
    title: 'Структурирование документа',
    description:
      'Превращает черновые заметки в чёткие спецификации, записки и технические документы, которые легко просматривать.',
    body: {
      sourceSha256:
        'a49adf83a4a8a2fd5e3c86a184d9658828908661be646a7fec6297a3d2c346ef',
      markdown: documentStructuringRu,
      coverage: 'full',
    },
  },
  'meeting-action-extraction': {
    title: 'Итоги и задачи встречи',
    description:
      'Находит в заметках и расшифровках встреч решения, ответственных, сроки, препятствия и последующие задачи.',
    body: {
      sourceSha256:
        '9e53656d2755810e3696b2dd3e72147b016fb1a48f8b456867d0cf321049cda3',
      markdown: meetingActionExtractionRu,
      coverage: 'full',
    },
  },
  'routine-drafting': {
    title: 'Составление автоматизации',
    description:
      'Проектирует автоматизации по расписанию: понятный запуск, ограниченные входные данные, пробная проверка и краткая сводка.',
    body: {
      sourceSha256:
        '255b77f53e6f680299c8078388c1f1d97f20b747ba578f750eca474c1a36f040',
      markdown: routineDraftingRu,
      coverage: 'full',
    },
  },
  'knowledge-base-filing': {
    title: 'Разбор в базу знаний',
    description:
      'Раскладывает записи из Универсальных входящих по группам Базы знаний: приводит в порядок названия, теги, краткие описания и связи.',
    body: {
      sourceSha256:
        '53bd39828b0d05c9988719bd4ef1a233338cfc2f2fae1d3adcaf42fde64fd951',
      markdown: knowledgeBaseFilingRu,
      coverage: 'full',
    },
  },
  'code-and-data-analysis': {
    title: 'Анализ кода и данных',
    description:
      'Ищет причины ошибок по гипотезам, проверяет SQL и наборы данных, граничные условия и воспроизводимость результата.',
    body: {
      sourceSha256:
        'ac1306e9f478df6555f3674fc8ed94029e6766b74eea1bc3378a2816ede46eeb',
      markdown: codeAndDataAnalysisRu,
      coverage: 'full',
    },
  },
  'catch-me-up': {
    title: 'Что я пропустил',
    description:
      'Рассказывает, что изменилось в почте, сообщениях, задачах и документах с вашего последнего визита.',
    body: {
      sourceSha256:
        '27c7b5555d976c6ecdee56ec8aa85ee56d6736afb769659a016e01cde8d5fb52',
      markdown: catchMeUpRu,
      coverage: 'full',
    },
  },
  'what-i-did-yesterday': {
    title: 'Что я делал вчера',
    description:
      'Собирает по вашей активности итог вчерашнего дня: для планёрки или ежедневной заметки.',
    body: {
      sourceSha256:
        '4f8810638cd812366c267425e9a6d8dbecee66775676ab4ea811134bd9c5036e',
      markdown: whatIDidYesterdayRu,
      coverage: 'full',
    },
  },
  'configure-agent': {
    title: 'Настройка агента',
    description:
      'Создаёт или меняет вашего агента: инструкции, инструменты, приложения и модель.',
    body: {
      sourceSha256:
        '72634ec2655d5eb8b542647ffddc4b00dad333eb34f614b205f6edc1e441e276',
      markdown: configureAgentRu,
      coverage: 'full',
    },
  },
  'compose-routines': {
    title: 'Создание автоматизаций',
    description:
      'Составляет или меняет автоматизацию: запуск по расписанию или событию, шаги агента и шаги с кодом.',
    body: {
      sourceSha256:
        '332c4f05de27c4d0f6020c82559610d75ca702a900a68783d99e8e7588c9e7b5',
      markdown: composeRoutinesRu,
      coverage: 'summary',
    },
  },
};

const BY_LANGUAGE: Partial<Record<Language, Record<string, BuiltinSkillText>>> =
  { ru: RU };

type SkillIdentity = Pick<
  RegisteredSkillSummary,
  'scopeKind' | 'slug' | 'title' | 'description'
>;

/** Only a skill Rox ships is translated; a person's own text stays as written. */
function builtinText(
  skill: Pick<RegisteredSkillSummary, 'scopeKind' | 'slug'>,
  language: Language
): BuiltinSkillText | undefined {
  if (skill.scopeKind !== 'system') return undefined;
  return BY_LANGUAGE[language]?.[skill.slug];
}

/** The title and description to show for a skill in the interface language. */
export function skillDisplayText(
  skill: SkillIdentity,
  language: Language
): { title: string; description: string } {
  const { title, description } = builtinText(skill, language) ?? skill;
  return { title, description };
}

export type SkillInstructionsTranslation = Pick<
  BuiltinSkillText['body'],
  'markdown' | 'coverage'
>;

/**
 * - `none`: the language has no translation of this skill, or needs none.
 * - `outdated`: there is one, made from a different text.
 */
export type SkillInstructionsReading =
  | { kind: 'none' }
  | { kind: 'outdated' }
  | ({ kind: 'translated' } & SkillInstructionsTranslation);

export function readSkillInstructions(
  skill: Pick<RegisteredSkillSummary, 'scopeKind' | 'slug'>,
  contentSha256: string,
  language: Language
): SkillInstructionsReading {
  const text = builtinText(skill, language);
  if (!text) return { kind: 'none' };
  const { sourceSha256, markdown, coverage } = text.body;
  if (contentSha256.trim().toLowerCase() !== sourceSha256)
    return { kind: 'outdated' };
  return { kind: 'translated', markdown, coverage };
}
