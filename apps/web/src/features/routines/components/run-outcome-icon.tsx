import CheckIcon from '@icon/system/regular/check.svg';
import CircleDashedIcon from '@icon/system/regular/circle-dashed.svg';
import ClockIcon from '@icon/system/regular/clock.svg';
import MinusIcon from '@icon/system/regular/minus.svg';
import StopIcon from '@icon/system/regular/stop.svg';
import XIcon from '@icon/system/regular/x.svg';
import { Match, Switch } from 'solid-js';
import type { RunOutcome } from '../core/step-history';
import { outcomeLabel } from './routine-run-detail';

/** How a run ended, as an icon that screen readers hear in words. */
export function RunOutcomeIcon(props: { outcome: RunOutcome }) {
  return (
    <span class="mt-0.5 flex size-4 items-center justify-center">
      <Switch>
        <Match when={props.outcome === 'succeeded'}>
          <CheckIcon class="size-4 text-success" />
        </Match>
        <Match when={props.outcome === 'failed'}>
          <XIcon class="size-4 text-failure" />
        </Match>
        <Match when={props.outcome === 'skipped'}>
          <CircleDashedIcon class="size-3.5 text-ink-muted" />
        </Match>
        <Match when={props.outcome === 'nothing'}>
          <MinusIcon class="size-3.5 text-ink-muted" />
        </Match>
        <Match when={props.outcome === 'stopped'}>
          <StopIcon class="size-3.5 text-ink-muted" />
        </Match>
        <Match when={props.outcome === 'running'}>
          <ClockIcon class="size-3.5 text-ink-muted" />
        </Match>
      </Switch>
      <span class="sr-only">{outcomeLabel(props.outcome)}</span>
    </span>
  );
}
