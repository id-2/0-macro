import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button } from '@ui';
import { createSignal, For, Show } from 'solid-js';
import { createFlowTrial } from '../primitives/flow-trial';
import type { RoutineFlowApi } from '../queries/routine-flow';

export function FlowTrialPanel(props: {
  api: RoutineFlowApi;
  scheduleId: string;
  revision: number;
  disabled: boolean;
  refreshHistory: () => Promise<unknown>;
}) {
  const [confirming, setConfirming] = createSignal<number>();
  const flow = createFlowTrial(props.api, {
    id: () => props.scheduleId,
    revision: () => props.revision,
    allowed: () => !props.disabled,
    refreshHistory: props.refreshHistory,
  });
  const start = () => {
    if (confirming() !== props.revision || props.disabled) return;
    setConfirming(undefined);
    fireAndForget(flow.act('start'), 'routines');
  };
  return (
    <div
      data-testid="flow-trial"
      class="flex flex-wrap items-center gap-2 text-xs"
    >
      <Show when={flow.trial()}>
        {(run) => (
          <>
            <span>
              {t('routinesUi.flowStart')} ·{' '}
              {run().status === 'running' && run().claimExpired
                ? t('routinesUi.flowTrialUnconfirmed')
                : t(`routinesUi.flowTrial_${run().status}`)}{' '}
              ·{' '}
              {t('routinesUi.flowRev')} {run().revision}
            </span>
            <code title={run().runId}>{run().runId.slice(0, 8)}</code>
            <span>
              {flow.usage()
                ? `${flow.usage()?.partial ? t('routinesUi.flowKnown') : t('routinesUi.flowPrice')} · ${((flow.usage()?.micros ?? 0) / 1_000_000).toFixed(6)} USD`
                : t('routinesUi.flowUsageUnknown')}
            </span>
            <Show when={run().drafts.length}>
              <details class="basis-full">
                <summary>
                  {t('routinesUi.flowDrafts')} ({run().drafts.length})
                </summary>
                <For each={run().drafts}>
                  {(draft) => <p class="break-words">{draft.summary}</p>}
                </For>
              </details>
            </Show>
          </>
        )}
      </Show>
      <Show when={flow.failed()}>
        <span role="alert">{t('routinesUi.flowTrialError')}</span>
      </Show>
      <Show
        when={flow.running()}
        fallback={
          <Show
            when={confirming() === props.revision}
            fallback={
              <Button
                size="sm"
                variant="secondary"
                disabled={
                  props.disabled ||
                  !flow.ready() ||
                  flow.busy() ||
                  (flow.failed() && !flow.retry())
                }
                onClick={() => setConfirming(props.revision)}
              >
                {flow.retry()
                  ? t('routinesUi.flowRetry')
                  : t('routinesUi.flowStart')}
              </Button>
            }
          >
            <span>{t('routinesUi.flowWarning')}</span>
            <Button
              size="sm"
              variant="secondary"
              disabled={props.disabled || flow.busy()}
              onClick={start}
            >
              {t('routinesUi.flowConfirm')}
            </Button>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => setConfirming(undefined)}
            >
              {t('routinesUi.flowCancel')}
            </Button>
          </Show>
        }
      >
        <Button
          size="sm"
          variant="secondary"
          disabled={flow.busy()}
          onClick={() => fireAndForget(flow.act('stop'), 'routines')}
        >
          {t('routinesUi.flowStop')}
        </Button>
      </Show>
      <Button
        size="sm"
        variant="ghost"
        disabled={flow.busy()}
        onClick={() => fireAndForget(flow.refresh(), 'routines')}
      >
        {t('routinesUi.flowUpdate')}
      </Button>
    </div>
  );
}
