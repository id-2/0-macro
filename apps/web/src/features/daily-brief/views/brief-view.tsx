import { formatLocale, t } from '@app/lib/i18n';
import { usePending } from '@app/observability/flow';
import { toast } from '@core/component/Toast/Toast';
import { deepEqual } from '@core/util/compareUtils';
import { fireAndForget } from '@core/util/fireAndForget';
import ArrowClockwiseIcon from '@icon/system/regular/arrow-clockwise.svg';
import SlidersIcon from '@icon/system/regular/sliders-horizontal.svg';
import { queryReadyGate } from '@queries/gate';
import { Button } from '@ui';
import {
  type Accessor,
  createEffect,
  createMemo,
  createSignal,
  type JSX,
  on,
  Show,
} from 'solid-js';
import { BriefPanel } from '../components/brief-panel';
import { BriefSettingsForm } from '../components/brief-settings-form';
import {
  type BriefSection,
  type BriefSourceId,
  composeBrief,
} from '../core/brief';
import { type BriefSettings, shownSources } from '../core/schedule';
import { createDayClaim } from '../primitives/day-claim';
import { isTabVisible } from '../primitives/interruption';
import {
  claimBriefDay,
  useBriefStateQuery,
  useSaveBriefSettings,
} from '../queries/brief-settings';

export type BriefViewProps = {
  now: Accessor<Date>;
  /** Reads the given sources, for as long as they are given. */
  createSections: (
    sources: Accessor<readonly BriefSourceId[]>
  ) => Accessor<readonly BriefSection[]>;
  /** The sources this person's app has. */
  available: Accessor<readonly BriefSourceId[]>;
  onOpenSource: (source: BriefSourceId) => void;
  onConnect: (source: BriefSourceId) => void;
  /** Names the brief where it is shown, given the date it is for. */
  heading: (date: string) => JSX.Element;
  /** After the brief's own buttons, as a window's close button. */
  headerEnd?: JSX.Element;
};

/** The brief and its settings, the same in the window and on Home. */
export function BriefView(props: BriefViewProps) {
  const state = useBriefStateQuery();
  const save = useSaveBriefSettings();
  const [configuring, setConfiguring] = createSignal(false);

  const settings = createMemo(() =>
    queryReadyGate(state) ? state.data.settings : undefined
  );
  // Whoever reads the brief once it is due has had it today, on any device.
  createDayClaim({
    state: () => (queryReadyGate(state) ? state.data : undefined),
    now: props.now,
    suits: isTabVisible,
    claim: claimBriefDay,
  });
  const sources = createMemo<readonly BriefSourceId[]>(
    () => {
      const chosen = settings();
      if (chosen) {
        const shown = shownSources(chosen);
        return props.available().filter((source) => shown.includes(source));
      }
      return state.isError ? props.available() : [];
    },
    [],
    { equals: deepEqual }
  );
  const sections = props.createSections(sources);
  const brief = createMemo(() => composeBrief(sections()));
  const waitingForSettings = () => !settings() && !state.isError;
  usePending(
    'daily_brief.sections',
    () => waitingForSettings() || brief().loading
  );

  const refreshing = createMemo(() =>
    sections().some((section) => section.fetching)
  );
  const [updatedAt, setUpdatedAt] = createSignal<Date>();
  createEffect(
    on(refreshing, (reading, wasReading) => {
      const complete = sections().every(
        ({ status, stale }) => status !== 'error' && !stale
      );
      if (wasReading && !reading && complete) setUpdatedAt(new Date());
    })
  );

  const date = () =>
    new Intl.DateTimeFormat(formatLocale(), {
      weekday: 'long',
      day: 'numeric',
      month: 'long',
    }).format(props.now());
  const change = async (next: BriefSettings) => {
    try {
      await save.mutateAsync(next);
    } catch {
      toast.failure(t('dailyBrief.saveFailed'));
    }
  };

  return (
    <div
      class="@container/brief flex min-w-0 flex-col gap-4"
      data-daily-brief=""
    >
      <header class="flex flex-wrap items-start justify-between gap-2 px-2">
        <div class="min-w-0">
          {props.heading(date())}
          <Show when={updatedAt()}>
            {(time) => (
              <p class="text-xs tabular-nums text-ink-muted">
                {t('dailyBrief.updatedAt', {
                  time: new Intl.DateTimeFormat(formatLocale(), {
                    hour: '2-digit',
                    minute: '2-digit',
                  }).format(time()),
                })}
              </p>
            )}
          </Show>
        </div>
        <div class="flex items-center gap-1">
          <Show when={!configuring()}>
            <Button
              variant="ghost"
              size="sm"
              disabled={refreshing()}
              onClick={() => {
                for (const section of sections()) section.retry();
              }}
            >
              <ArrowClockwiseIcon class="size-4" />
              {t('dailyBrief.refresh')}
            </Button>
          </Show>
          <Button
            variant="ghost"
            size="sm"
            aria-pressed={configuring()}
            onClick={() => setConfiguring((open) => !open)}
          >
            <SlidersIcon class="size-4" />
            {configuring() ? t('dailyBrief.done') : t('dailyBrief.customize')}
          </Button>
          {props.headerEnd}
        </div>
      </header>

      <Show
        when={configuring()}
        fallback={
          <BriefPanel
            brief={
              waitingForSettings() ? { ...brief(), loading: true } : brief()
            }
            now={props.now()}
            nothingChosen={!waitingForSettings() && sources().length === 0}
            onOpenSource={props.onOpenSource}
            onConnect={props.onConnect}
          />
        }
      >
        <BriefSettingsForm
          settings={settings()}
          failed={state.isError}
          available={props.available()}
          onChange={(next) => fireAndForget(change(next), 'daily-brief')}
          onRetry={() => fireAndForget(state.refetch(), 'daily-brief')}
        />
      </Show>
    </div>
  );
}
