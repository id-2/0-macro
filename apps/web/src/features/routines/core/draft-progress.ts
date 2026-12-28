import { t } from '@app/lib/i18n';
import type { DraftJobProgress } from '@service-scheduled-action/generated/schemas';
import { match } from 'ts-pattern';

/** Where a milestone is: passed, under way, or still to come. */
type MilestoneState = 'done' | 'now' | 'next';

/** The three things drafting does, in order. */
type MilestoneStep = 'find' | 'write' | 'check';

export type DraftMilestone = {
  step: MilestoneStep;
  state: MilestoneState;
  /** What it did, does, or will do. */
  label: string;
  /** More about it, under its label. */
  detail?: string;
};

/** What the check milestone is doing: checking, fixing what failed, or done. */
type CheckActivity = 'checking' | 'fixing' | 'finishing';

/** What a draft is doing now, for a status in a word or two. */
export type DraftActivity = 'finding' | 'writing' | CheckActivity;

type FoundNames = NonNullable<DraftJobProgress['names']>;
type FoundName = FoundNames['found'][number];
type LeftName = FoundNames['left'][number];
type ItemKind = FoundName['kind'];

type KindWords = { one: string; many: string };

/**
 * How a person calls each kind of item, as the app names them; a kind a newer
 * server reports reads as an item.
 */
function kindWords(kind: ItemKind | null | undefined): KindWords {
  return match(kind)
    .returnType<KindWords>()
    .with('channel', () => ({
      one: t('routinesUi.kind_channel'),
      many: t('routinesUi.kinds_channel'),
    }))
    .with('person', () => ({
      one: t('routinesUi.kind_person'),
      many: t('routinesUi.kinds_person'),
    }))
    .with('project', () => ({
      one: t('routinesUi.kind_project'),
      many: t('routinesUi.kinds_project'),
    }))
    .with('initiative', () => ({
      one: t('routinesUi.kind_initiative'),
      many: t('routinesUi.kinds_initiative'),
    }))
    .with('document', () => ({
      one: t('routinesUi.kind_document'),
      many: t('routinesUi.kinds_document'),
    }))
    .with('task', () => ({
      one: t('routinesUi.kind_task'),
      many: t('routinesUi.kinds_task'),
    }))
    .with('database', () => ({
      one: t('routinesUi.kind_database'),
      many: t('routinesUi.kinds_database'),
    }))
    .with('agent', () => ({
      one: t('routinesUi.kind_agent'),
      many: t('routinesUi.kinds_agent'),
    }))
    .with('label', () => ({
      one: t('routinesUi.kind_label'),
      many: t('routinesUi.kinds_label'),
    }))
    .with('tag', () => ({
      one: t('routinesUi.kind_tag'),
      many: t('routinesUi.kinds_tag'),
    }))
    .with('channel_label', () => ({
      one: t('routinesUi.kind_channel_label'),
      many: t('routinesUi.kinds_channel_label'),
    }))
    .with(null, undefined, () => ({
      one: t('routinesUi.kind_item'),
      many: t('routinesUi.kinds_item'),
    }))
    .exhaustive(() => ({
      one: t('routinesUi.kind_item'),
      many: t('routinesUi.kinds_item'),
    }));
}

/** A name as the app shows it: a channel with its #. */
function shownName(kind: ItemKind | null | undefined, name: string) {
  return kind === 'channel' ? `#${name.replace(/^#/, '')}` : name;
}

/** An item found, as the person would say it: "your Finance label". */
function foundPhrase(item: FoundName): string {
  if (item.kind === 'channel' || item.kind === 'person') {
    return shownName(item.kind, item.name);
  }
  return t('routinesUi.foundYours', {
    name: item.name,
    kind: kindWords(item.kind).one,
  });
}

/** Why a name was left for the person: none or several items have it. */
function leftPhrase(left: LeftName): string {
  const words = kindWords(left.kind);
  const name = shownName(left.kind, left.name);
  return left.matches > 1
    ? t('routinesUi.nameMatchesSeveral', {
        matches: left.matches,
        kinds: words.many,
        name,
      })
    : t('routinesUi.nameMatchesNone', { kind: words.one, name });
}

function capitalized(text: string) {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** What the person picks themselves, before saving. */
function leftDetail(left: LeftName[]): string | undefined {
  const [first, ...rest] = left;
  if (!first) return undefined;
  if (rest.length === 0) {
    const phrase = capitalized(leftPhrase(first));
    return first.matches > 1
      ? t('routinesUi.pickWhich', { phrase })
      : t('routinesUi.pickOne', { phrase });
  }
  return t('routinesUi.pickSeveral', {
    total: left.length,
    list: left.map(leftPhrase).join('; '),
  });
}

const ORDER: MilestoneStep[] = ['find', 'write', 'check'];

/** The milestone under way at each stage. */
function current(progress: DraftJobProgress): MilestoneStep {
  return (
    match(progress.stage)
      .with('started', () => 'find' as const)
      .with('found', 'writing', () => 'write' as const)
      .with('checked', 'fixing', () => 'check' as const)
      // A stage a newer server reports: the first milestone stays under way.
      .exhaustive(() => 'find' as const)
  );
}

/** What was found, by name: a server that reports only a count says that. */
function foundMilestone(
  progress: DraftJobProgress
): Pick<DraftMilestone, 'label' | 'detail'> {
  const names = progress.names;
  if (!names) {
    const found = progress.found;
    if (!found) return { label: t('routinesUi.readRequest') };
    return {
      label:
        found === 1
          ? t('routinesUi.foundNamed')
          : t('routinesUi.foundNamedCount', { total: found }),
    };
  }
  const phrases = names.found.map(foundPhrase);
  const [first, second, ...rest] = phrases;
  const detail = leftDetail(names.left);
  if (!first) {
    return {
      label: names.left.length
        ? t('routinesUi.lookedUp')
        : t('routinesUi.readRequest'),
      detail,
    };
  }
  if (!second) return { label: t('routinesUi.foundOne', { first }), detail };
  if (rest.length === 0)
    return { label: t('routinesUi.foundTwo', { first, second }), detail };
  return {
    label: t('routinesUi.foundMore', { first, second, rest: rest.length }),
    detail: detail ?? t('routinesUi.foundAlso', { rest: rest.join(', ') }),
  };
}

function findMilestone(
  state: MilestoneState,
  progress: DraftJobProgress
): Pick<DraftMilestone, 'label' | 'detail'> {
  return match(state)
    .with('next', () => ({ label: t('routinesUi.lookUp') }))
    .with('now', () => ({
      label: t('routinesUi.lookingUp'),
      detail: t('routinesUi.lookingUpDetail'),
    }))
    .with('done', () => foundMilestone(progress))
    .exhaustive();
}

function writeMilestone(
  state: MilestoneState,
  progress: DraftJobProgress
): Pick<DraftMilestone, 'label' | 'detail'> {
  const steps = progress.check?.steps ?? [];
  return match(state)
    .with('next', () => ({ label: t('routinesUi.writeSteps') }))
    .with('now', () => ({
      label: t('routinesUi.writingSteps'),
      detail: t('routinesUi.writingStepsDetail'),
    }))
    .with('done', () => {
      if (steps.length === 0) return { label: t('routinesUi.wroteSteps') };
      const titles = steps.map((step) => step.title).filter(Boolean);
      return {
        label: t('routinesUi.wroteStepsCount', { count: steps.length }),
        detail: titles.length ? titles.join(' · ') : undefined,
      };
    })
    .exhaustive();
}

/** What the last milestone is doing once the drafter has reached it. */
function checking(progress: DraftJobProgress): CheckActivity {
  const check = progress.check;
  if (progress.stage === 'fixing' || (check && !check.ok)) return 'fixing';
  // A check that passed: the draft is done but for saving it.
  if (check?.ok) return 'finishing';
  return 'checking';
}

function checkMilestone(
  state: MilestoneState,
  progress: DraftJobProgress
): Pick<DraftMilestone, 'label' | 'detail'> {
  if (state === 'next') return { label: t('routinesUi.checkRuns') };
  const problems = progress.check?.problems ?? 0;
  return match(checking(progress))
    .with('fixing', () => ({
      label:
        problems > 1
          ? t('routinesUi.fixingProblems')
          : t('routinesUi.fixingProblem'),
      detail:
        problems > 1 ? t('routinesUi.problemsToFix', { problems }) : undefined,
    }))
    .with('finishing', () => ({
      label: t('routinesUi.finishingUp'),
      detail: progress.check?.name || undefined,
    }))
    .with('checking', () => ({
      label: t('routinesUi.checkingRuns'),
      detail: t('routinesUi.checkingRunsDetail'),
    }))
    .exhaustive();
}

/**
 * The milestones of a draft still drafting. Each moves on when the drafter
 * reports it, never on a timer, so a draft that takes 10 seconds and one
 * that takes a minute read the same.
 */
export function draftMilestones(progress: DraftJobProgress): DraftMilestone[] {
  const at = ORDER.indexOf(current(progress));
  const stateOf = (step: MilestoneStep): MilestoneState => {
    const index = ORDER.indexOf(step);
    if (index < at) return 'done';
    return index === at ? 'now' : 'next';
  };
  const find = stateOf('find');
  const write = stateOf('write');
  const check = stateOf('check');
  return [
    { step: 'find', state: find, ...findMilestone(find, progress) },
    { step: 'write', state: write, ...writeMilestone(write, progress) },
    { step: 'check', state: check, ...checkMilestone(check, progress) },
  ];
}

/** What a draft still drafting is doing now. */
export function draftActivity(progress: DraftJobProgress): DraftActivity {
  return match(current(progress))
    .with('find', () => 'finding' as const)
    .with('write', () => 'writing' as const)
    .with('check', () => checking(progress))
    .exhaustive();
}
