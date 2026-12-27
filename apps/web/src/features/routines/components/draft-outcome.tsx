import { t } from '@app/lib/i18n';
import { createUniqueId, For, type JSX, Show } from 'solid-js';
import type { DraftOutcome } from '../core/draft-outcome';
import { RoutineSurface } from './routine-editor';

function OutcomeRow(props: { label: string; children: JSX.Element }) {
  return (
    <div class="grid gap-x-4 gap-y-0.5 @[34rem]/routine:grid-cols-[10rem_1fr]">
      <dt class="text-ink-muted">{props.label}</dt>
      <dd class="min-w-0 text-ink wrap-anywhere">{props.children}</dd>
    </div>
  );
}

/** A list in a line, or what is missing before there is one. */
function OutcomeList(props: { items: string[]; empty: string }) {
  return (
    <Show
      when={props.items.length}
      fallback={<span class="text-ink-muted">{props.empty}</span>}
    >
      <ul class="grid gap-0.5">
        <For each={props.items}>{(item) => <li>{item}</li>}</For>
      </ul>
    </Show>
  );
}

/**
 * What the routine being created will do: what starts it, its steps, the
 * access it works with, and what happens after Create.
 */
export function DraftOutcomeCard(props: { outcome: DraftOutcome }) {
  const headingId = createUniqueId();
  return (
    <section aria-labelledby={headingId} class="min-w-0">
      <RoutineSurface class="px-6 py-5 @max-[600px]/routine:px-4">
        <h2 id={headingId} class="mb-3 text-sm font-semibold text-ink">
          {t('routinesUi.outcomeTitle')}
        </h2>
        <dl class="grid gap-3 text-sm">
          <OutcomeRow label={t('routinesUi.outcomeStarts')}>
            <OutcomeList
              items={props.outcome.starts}
              empty={t('routinesUi.outcomeNoTrigger')}
            />
          </OutcomeRow>
          <OutcomeRow label={t('routinesUi.outcomeDoes')}>
            <OutcomeList
              items={props.outcome.does}
              empty={t('routinesUi.outcomeNoSteps')}
            />
          </OutcomeRow>
          <OutcomeRow label={t('routinesUi.outcomeAccess')}>
            {props.outcome.access.join(' ')}
          </OutcomeRow>
          <OutcomeRow label={t('routinesUi.outcomeAfter')}>
            {props.outcome.after.join(' ')}
          </OutcomeRow>
        </dl>
      </RoutineSurface>
    </section>
  );
}
