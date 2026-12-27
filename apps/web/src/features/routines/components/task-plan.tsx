import { formatLocale, t } from '@app/lib/i18n';
import { Button, Card, Spinner, TextField } from '@ui';
import { createSignal, For, type JSX, Match, Show, Switch } from 'solid-js';
import type { TaskPlanState } from '../core/task-plan';

type PlanStep = Extract<
  TaskPlanState,
  { t: 'planned' }
>['plan']['steps'][number];

function StepUses(props: { step: PlanStep }) {
  const steps = () =>
    new Intl.ListFormat(formatLocale(), { type: 'conjunction' }).format(
      props.step.uses.map((index) => String(index + 1))
    );
  return (
    <Show when={props.step.uses.length}>
      <span class="text-xs text-ink-muted">
        {t('taskPlan.uses', { count: props.step.uses.length, steps: steps() })}
      </span>
    </Show>
  );
}

function PlanSteps(props: {
  plan: Extract<TaskPlanState, { t: 'planned' }>['plan'];
}) {
  return (
    <div class="grid min-w-0 gap-3">
      <div class="grid gap-0.5">
        <h4 class="text-xs text-ink-muted">{t('taskPlan.goal')}</h4>
        <p class="text-sm text-ink wrap-anywhere">{props.plan.goal}</p>
      </div>
      <ol aria-label={t('taskPlan.steps')} class="grid min-w-0 gap-2.5">
        <For each={props.plan.steps}>
          {(step, index) => (
            <li class="flex min-w-0 gap-2.5 text-sm">
              <span aria-hidden="true" class="w-4 shrink-0 text-ink-muted">
                {index() + 1}
              </span>
              <span class="grid min-w-0 gap-0.5 wrap-anywhere">
                <span class="font-medium text-ink">{step.title}</span>
                <span class="text-ink-muted">{step.description}</span>
                <StepUses step={step} />
              </span>
            </li>
          )}
        </For>
      </ol>
    </div>
  );
}

function Waiting(props: { label: string }) {
  return (
    <p class="flex items-center gap-2 text-sm text-ink">
      <Spinner size="sm" decorative />
      {props.label}
    </p>
  );
}

/** The one thing to ask before planning. Its answer lives here until sent. */
function PlanQuestion(props: {
  question: string;
  onAnswer(answer: string): void;
}) {
  const [answer, setAnswer] = createSignal('');
  return (
    <form
      class="grid gap-2"
      onSubmit={(event) => {
        event.preventDefault();
        if (answer().trim()) props.onAnswer(answer());
      }}
    >
      <h4 class="text-xs text-ink-muted">{t('taskPlan.question')}</h4>
      <p class="text-sm text-ink wrap-anywhere">{props.question}</p>
      <TextField value={answer()} onChange={setAnswer}>
        <TextField.Label class="sr-only">
          {t('taskPlan.answer')}
        </TextField.Label>
        <TextField.TextArea
          autoResize
          rows={2}
          placeholder={t('taskPlan.answer')}
        />
      </TextField>
      <div class="flex justify-end">
        <Button
          type="submit"
          size="md"
          variant="primary"
          disabled={!answer().trim()}
        >
          {t('taskPlan.continue')}
        </Button>
      </div>
    </form>
  );
}

/**
 * What AI would do for a described task, in the describe box's place: the
 * plan, its question, or why there is none. Nothing here saves or runs.
 */
export function TaskPlanPreview(props: {
  state: Exclude<TaskPlanState, { t: 'idle' }>;
  onAnswer(answer: string): void;
  onRetry(): void;
  onCreate(): void;
  /** Leaves the plan for the task it came from. */
  onBack(): void;
}): JSX.Element {
  const at = <K extends TaskPlanState['t']>(tag: K) =>
    props.state.t === tag
      ? (props.state as Extract<TaskPlanState, { t: K }>)
      : undefined;
  const busy = () =>
    props.state.t === 'planning' || props.state.t === 'drafting';
  return (
    <section aria-label={t('taskPlan.title')} class="grid min-w-0 gap-2">
      <Card variant="filled" depth={3} class="grid min-w-0 gap-3 px-3.5 py-3">
        <div class="grid min-w-0 gap-0.5">
          <h3 class="text-xs text-ink-muted">{t('taskPlan.task')}</h3>
          <p class="max-h-40 overflow-y-auto whitespace-pre-wrap text-sm text-ink-muted wrap-anywhere">
            {props.state.task}
          </p>
        </div>
        <div
          aria-live="polite"
          class="grid min-w-0 gap-3 border-t border-edge-muted pt-3"
        >
          <Switch>
            <Match when={at('planning')}>
              <Waiting label={t('taskPlan.planning')} />
            </Match>
            <Match when={at('question')}>
              {(state) => (
                <PlanQuestion
                  question={state().question}
                  onAnswer={props.onAnswer}
                />
              )}
            </Match>
            <Match when={at('blocked')}>
              {(state) => (
                <div class="grid gap-0.5 text-sm">
                  <p class="font-medium text-ink">
                    {t(`taskPlan.blocked_${state().reason}`)}
                  </p>
                  <p class="text-ink-muted wrap-anywhere">
                    {state().explanation}
                  </p>
                </div>
              )}
            </Match>
            <Match when={at('failed')}>
              {(state) => (
                <p role="alert" class="text-sm text-failure">
                  {t(`taskPlan.failed_${state().reason}`)}
                </p>
              )}
            </Match>
            <Match when={at('planned') ?? at('drafting')}>
              {(state) => <PlanSteps plan={state().plan} />}
            </Match>
          </Switch>
          <Show when={at('drafting')}>
            <Waiting label={t('taskPlan.drafting')} />
          </Show>
          <Show when={at('planned')?.error}>
            {(error) => (
              <p role="alert" class="text-sm text-failure">
                {error()}
              </p>
            )}
          </Show>
        </div>
        <div class="flex flex-wrap items-center justify-between gap-2">
          <Button size="md" variant="ghost" onClick={() => props.onBack()}>
            {busy() ? t('taskPlan.cancel') : t('taskPlan.back')}
          </Button>
          <Show when={at('failed')}>
            {(state) => (
              // The same task would be too long again.
              <Show when={state().reason !== 'invalid_task'}>
                <Button
                  size="md"
                  variant="primary"
                  onClick={() => props.onRetry()}
                >
                  {t('taskPlan.retry')}
                </Button>
              </Show>
            )}
          </Show>
          <Show when={at('planned')}>
            <Button
              size="md"
              variant="primary"
              onClick={() => props.onCreate()}
            >
              {t('taskPlan.create')}
            </Button>
          </Show>
        </div>
      </Card>
      <p class="px-1 text-xs text-ink-muted">
        {t('taskPlan.nothingYet')}
        <Show when={at('planned')}> {t('taskPlan.createHint')}</Show>
      </p>
    </section>
  );
}
