import { relativeAge } from '@app/features/agents-view/core/format-age';
import { t } from '@app/lib/i18n';
import CheckIcon from '@icon/system/regular/check-square.svg';
import HardDrivesIcon from '@icon/system/regular/hard-drives.svg';
import RobotIcon from '@icon/system/regular/robot.svg';
import { Button, cn } from '@ui';
import { For, type JSX, Show } from 'solid-js';
import { HomeHint } from '../HomeHint';
import { formatCheckedAt } from '../HomeWidgetFrame';

/** A computer with ROXD the viewer's agents can run on. */
export type RoxdMachine = {
  id: string;
  name: string;
  place: 'cloud' | 'own' | 'team';
  connected: boolean;
  lastConnectedAt?: string;
};

export type HomeIndicator = {
  /** Missing until it is known; `failed` then tells loading from failure. */
  value?: string;
  failed?: boolean;
  /** Adds to what the indicator means, such as why the value is incomplete. */
  note?: string;
  checkedAt?: Date;
};

export type StatusWidgetProps = {
  roxd: {
    /** Missing until the list has loaded. */
    machines?: readonly RoxdMachine[];
    failed: boolean;
    delayMs?: number;
    checkedAt?: Date;
  };
  agents: HomeIndicator;
  tasks: HomeIndicator;
  disk: HomeIndicator;
  onOpenRoxd: () => void;
};

const PLACE_LABEL = {
  cloud: 'home.roxdPlaceCloud',
  own: 'home.roxdPlaceOwn',
  team: 'home.roxdPlaceTeam',
} as const;

function StatusDot(props: { on: boolean; pulse?: boolean }) {
  return (
    <span
      aria-hidden="true"
      class={cn(
        'size-2 shrink-0 rounded-full',
        props.on ? 'bg-success' : 'border border-ink-extra-muted',
        props.on && props.pulse && 'motion-safe:animate-pulse'
      )}
    />
  );
}

function RoxdMachineRow(props: { machine: RoxdMachine }) {
  const lastSeen = () => {
    const at = props.machine.lastConnectedAt;
    return at
      ? t('home.roxdLastSeen', { time: relativeAge(Date.parse(at)) })
      : t('home.roxdNeverSeen');
  };
  return (
    <li class="flex items-start gap-2">
      <span class="flex h-lh items-center">
        <StatusDot on={props.machine.connected} />
      </span>
      <span class="min-w-0">
        <span class="block font-medium">{props.machine.name}</span>
        <span class="block text-ink-muted">
          {t(PLACE_LABEL[props.machine.place])}
          {'. '}
          {props.machine.connected ? t('home.roxdOnline') : lastSeen()}
        </span>
      </span>
    </li>
  );
}

const INDICATOR_CLASS =
  'flex min-h-11 w-full min-w-0 items-center gap-2.5 px-2.5 py-1.5 text-left hover:bg-hover';

function IndicatorText(props: { title: string; value: string }) {
  return (
    <span class="min-w-0">
      <span class="block text-xs text-ink-muted">{props.title}</span>
      <span class="block text-sm font-medium tabular-nums text-ink wrap-break-word">
        {props.value}
      </span>
    </span>
  );
}

function RoxdIndicator(props: StatusWidgetProps) {
  const machines = () => props.roxd.machines ?? [];
  const connected = () => machines().some((machine) => machine.connected);
  const state = () => {
    if (!props.roxd.machines)
      return props.roxd.failed ? t('home.unknown') : t('home.loading');
    if (machines().length === 0) return t('home.roxdNone');
    return connected() ? t('home.roxdOnline') : t('home.roxdOffline');
  };
  const value = () =>
    connected() && props.roxd.delayMs !== undefined
      ? `${state()}, ${t('home.roxdDelay', { ms: props.roxd.delayMs })}`
      : state();

  return (
    <HomeHint
      label={`${t('home.roxdTitle')}: ${value()}. ${t('home.roxdHint')}`}
      class={INDICATOR_CLASS}
      content={
        <div class="flex flex-col gap-2">
          <Show
            when={machines().length > 0}
            fallback={
              <Show when={props.roxd.machines}>
                <p>{t('home.roxdNoneHelp')}</p>
              </Show>
            }
          >
            <ul class="flex flex-col gap-1.5">
              <For each={machines()}>
                {(machine) => <RoxdMachineRow machine={machine} />}
              </For>
            </ul>
          </Show>
          <p class="text-ink-muted">{t('home.roxdHint')}</p>
          <Show when={props.roxd.checkedAt}>
            {(at) => <p class="text-ink-muted">{formatCheckedAt(at())}</p>}
          </Show>
          <Button
            variant="secondary"
            size="xs"
            class="self-start"
            onClick={() => props.onOpenRoxd()}
          >
            {t('home.roxdSettings')}
          </Button>
        </div>
      }
    >
      <span class="flex size-4 shrink-0 items-center justify-center">
        <StatusDot on={connected()} pulse />
      </span>
      <IndicatorText title={t('home.roxdTitle')} value={value()} />
    </HomeHint>
  );
}

function Indicator(props: {
  icon: JSX.Element;
  title: string;
  hint: string;
  indicator: HomeIndicator;
}) {
  const value = () =>
    props.indicator.value ??
    (props.indicator.failed ? t('home.unknown') : t('home.loading'));
  const hint = () =>
    props.indicator.note ? `${props.hint} ${props.indicator.note}` : props.hint;
  return (
    <HomeHint
      label={`${props.title}: ${value()}. ${hint()}`}
      class={INDICATOR_CLASS}
      content={
        <>
          <p>{hint()}</p>
          <Show when={props.indicator.checkedAt}>
            {(at) => (
              <p class="mt-1.5 text-ink-muted">{formatCheckedAt(at())}</p>
            )}
          </Show>
        </>
      }
    >
      {props.icon}
      <IndicatorText title={props.title} value={value()} />
    </HomeHint>
  );
}

/** The indicators at the top of Home, each explaining what it counts. */
export function StatusWidget(props: StatusWidgetProps) {
  return (
    <section
      data-testid="mac-status-widget"
      aria-label={t('home.statusTitle')}
      class="@container/status h-full rounded-2xl border border-edge-muted bg-[var(--color-card,var(--color-surface))] p-1.5"
    >
      <div class="grid grid-cols-1 gap-1 @sm/status:grid-cols-2 @3xl/status:grid-cols-4">
        <RoxdIndicator {...props} />
        <Indicator
          icon={<RobotIcon class="size-4 shrink-0 text-ink-muted" />}
          title={t('home.agentsTitle')}
          hint={t('home.agentsHint')}
          indicator={props.agents}
        />
        <Indicator
          icon={<CheckIcon class="size-4 shrink-0 text-ink-muted" />}
          title={t('home.tasksOpenTitle')}
          hint={t('home.tasksOpenHint')}
          indicator={props.tasks}
        />
        <Indicator
          icon={<HardDrivesIcon class="size-4 shrink-0 text-ink-muted" />}
          title={t('home.diskTitle')}
          hint={t('home.diskHint')}
          indicator={props.disk}
        />
      </div>
    </section>
  );
}
