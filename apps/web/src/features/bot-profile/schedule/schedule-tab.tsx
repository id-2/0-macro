import type { BlockReason } from '@app/features/routines/core/block-reasons';
import { SettingsRowsSkeleton } from '@app/features/settings/components/settings-skeletons';
import { SettingsSurface } from '@app/features/settings/primitives';
import { formatMicros } from '@app/features/usage/core/bot-limit';
import { formatLocale, t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import CaretLeftIcon from '@icon/system/regular/caret-left.svg';
import CaretRightIcon from '@icon/system/regular/caret-right.svg';
import { Button, Tabs } from '@ui';
import {
  createMemo,
  createSignal,
  For,
  Match,
  onCleanup,
  Show,
  Switch,
} from 'solid-js';
import { match } from 'ts-pattern';
import { LoadFailed } from '../components/loaded';
import { type RunsSource, useBotProfile } from '../context/bot-profile-context';
import type { ProfileTabProps } from '../views/shared/tabs';
import {
  type Automation,
  type BotAutomations,
  forecast,
  isActive,
  LANES,
  laneOf,
  overlaps,
} from './automations';
import { addDays, type Day, dayOf, daysFrom, weekStart } from './days';
import { RibbonAxis, RibbonLane, type RibbonView } from './lane';
import { dayInWords, daysInWords, eventName } from './words';

type Range = 'day' | 'week';

const CLOCK_MS = 30_000;

/** What the shown day and the next month will likely cost. */
function ForecastPanel(props: {
  automations: readonly Automation[];
  runs: RunsSource;
  day: Day;
  today: Day;
  zone: string;
  now: number;
}) {
  const total = createMemo(() => {
    const runs = props.runs.data();
    return (
      runs &&
      forecast(props.automations, runs, {
        day: props.day,
        zone: props.zone,
        now: props.now,
      })
    );
  });
  const amount = (micros: number) =>
    `≈ ${formatMicros(Math.round(micros), formatLocale())}`;

  return (
    <section
      aria-label={t('botSchedule.forecast')}
      class="grid min-w-0 gap-2 rounded-xl border border-edge-muted px-4 py-3"
    >
      <h2 class="flex flex-wrap items-center gap-2 text-sm font-medium text-ink">
        {t('botSchedule.forecast')}
        <Show when={(total()?.unknown ?? 0) > 0}>
          <span class="rounded-full bg-active px-2 py-0.5 text-xs text-ink-muted">
            {t('botSchedule.forecastEstimate')}
          </span>
        </Show>
      </h2>
      <Show
        when={total()}
        fallback={
          <Show
            when={props.runs.status() === 'failed'}
            fallback={
              <SettingsRowsSkeleton
                label={t('botSchedule.loading')}
                count={1}
                control="none"
              />
            }
          >
            <LoadFailed
              message={t('botSchedule.forecastFailed')}
              onRetry={() => props.runs.retry()}
            />
          </Show>
        }
      >
        {(found) => {
          // With nothing to go by, no amount says more than a wrong one.
          const nothingKnown = () =>
            found().unknown > 0 &&
            found().unknown === props.automations.filter(isActive).length;
          const shown = (micros: number) =>
            nothingKnown() ? t('botSchedule.forecastUnknown') : amount(micros);
          return (
            <>
              <dl class="flex flex-wrap gap-x-8 gap-y-2">
                <div>
                  <dt class="text-xs text-ink-muted">
                    {props.day === props.today
                      ? t('botSchedule.forecastToday')
                      : t('botSchedule.forecastDay')}
                  </dt>
                  <dd class="text-base font-medium tabular-nums text-ink">
                    {shown(found().dayMicros)}
                  </dd>
                </div>
                <div>
                  <dt class="text-xs text-ink-muted">
                    {t('botSchedule.forecastMonth')}
                  </dt>
                  <dd class="text-base font-medium tabular-nums text-ink">
                    {shown(found().monthMicros)}
                  </dd>
                </div>
              </dl>
              <p class="text-xs text-ink-muted">
                {t('botSchedule.forecastBasis')}
                <Show when={found().unknown > 0}>
                  {' '}
                  {t('botSchedule.forecastMissing', {
                    count: found().unknown,
                  })}
                </Show>
              </p>
            </>
          );
        }}
      </Show>
    </section>
  );
}

function OverlapNotices(props: { automations: BotAutomations }) {
  return (
    <For each={overlaps(props.automations)}>
      {({ automation, other, event }) => (
        <p
          role="note"
          class="rounded-xl border border-edge bg-warning-bg px-4 py-3 text-sm break-words text-ink"
        >
          {other.botName
            ? t('botSchedule.overlap', {
                name: automation.name,
                other: other.name,
                bot: other.botName,
                event: eventName(event),
              })
            : t('botSchedule.overlapUnnamed', {
                name: automation.name,
                other: other.name,
                event: eventName(event),
              })}
        </p>
      )}
    </For>
  );
}

function Ribbon(props: ProfileTabProps & { automations: BotAutomations }) {
  const { capabilities, host } = useBotProfile();
  const zone = capabilities.timeZone();
  const links = capabilities.links(() => props.bot.id);
  const own = () => props.automations.own;
  const runs = capabilities.runs(own);
  const [now, setNow] = createSignal(Date.now());
  const ticking = setInterval(() => setNow(Date.now()), CLOCK_MS);
  onCleanup(() => clearInterval(ticking));

  const [range, setRange] = createSignal<Range>('day');
  // Undefined follows today, over midnight too.
  const [picked, setPicked] = createSignal<Day>();
  const today = () => dayOf(now(), zone());
  const day = () => picked() ?? today();
  const days = createMemo(() =>
    range() === 'day' ? [day()] : daysFrom(weekStart(day()), 7)
  );
  const showsToday = () => days().includes(today());
  const move = (direction: 1 | -1) => {
    const next = addDays(day(), direction * (range() === 'day' ? 1 : 7));
    setPicked(next === today() ? undefined : next);
  };
  const title = () =>
    range() === 'day'
      ? dayInWords(day(), zone())
      : daysInWords(days()[0] ?? day(), days().at(-1) ?? day(), zone());
  const view = (): RibbonView => ({
    days: days(),
    zone: zone(),
    now: now(),
    runs: runs.data(),
  });

  const fix = (automation: Automation, reason: BlockReason) =>
    match(reason)
      .with('bot_paused', () =>
        fireAndForget(props.pause.resume(), 'bot-profile')
      )
      .with('failures', 'awaiting_dry_run', () =>
        links.openAutomation(automation.id)
      )
      .with('daily_limit', 'bot_cap', () => links.openTab('spend'))
      .with('missing_connection', () => host.openConnections())
      .with('needs_login', () => links.openTab('connections'))
      .with('plan_limit', () => links.openPlans())
      .exhaustive();

  return (
    <>
      <OverlapNotices automations={props.automations} />
      <div class="grid min-w-0 gap-3">
        <div class="flex min-w-0 flex-wrap items-center justify-between gap-3">
          <div class="flex min-w-0 items-center gap-1">
            <Button
              size="icon-sm"
              variant="ghost"
              aria-label={
                range() === 'day'
                  ? t('botSchedule.previousDay')
                  : t('botSchedule.previousWeek')
              }
              onClick={() => move(-1)}
            >
              <CaretLeftIcon class="size-4" />
            </Button>
            <Button
              size="icon-sm"
              variant="ghost"
              aria-label={
                range() === 'day'
                  ? t('botSchedule.nextDay')
                  : t('botSchedule.nextWeek')
              }
              onClick={() => move(1)}
            >
              <CaretRightIcon class="size-4" />
            </Button>
            <h2
              aria-live="polite"
              class="min-w-0 pl-1 text-base font-medium text-ink first-letter:uppercase"
            >
              {title()}
            </h2>
            <Show when={!showsToday()}>
              <Button
                size="sm"
                variant="ghost"
                onClick={() => setPicked(undefined)}
              >
                {t('botSchedule.today')}
              </Button>
            </Show>
          </div>
          <Tabs
            aria-label={t('botSchedule.range')}
            size="sm"
            touch="pills"
            options={[
              { value: 'day', label: t('botSchedule.day') },
              { value: 'week', label: t('botSchedule.week') },
            ]}
            value={range()}
            onChange={setRange}
          />
        </div>
        <SettingsSurface class="min-w-0 px-2 py-2 @[620px]:px-3">
          <RibbonAxis view={view()} today={today()} />
          <div>
            <For each={LANES}>
              {(lane) => (
                <RibbonLane
                  lane={lane}
                  automations={laneOf(own(), lane, days(), zone())}
                  view={view()}
                  fixing={props.pause.pending()}
                  onOpen={(id) => links.openAutomation(id)}
                  onFix={fix}
                />
              )}
            </For>
          </div>
        </SettingsSurface>
        <p class="flex flex-wrap justify-between gap-x-4 gap-y-1 px-1 text-xs text-ink-muted">
          <span>
            {t('botSchedule.active', { count: own().filter(isActive).length })}
          </span>
          <span>{t('botSchedule.zone', { zone: zone() })}</span>
        </p>
      </div>
      <ForecastPanel
        automations={own()}
        runs={runs}
        day={day()}
        today={today()}
        zone={zone()}
        now={now()}
      />
    </>
  );
}

/** The bot's day, or week, by what sets its automations off. */
export function ScheduleTab(props: ProfileTabProps) {
  const { capabilities } = useBotProfile();
  const source = capabilities.automations(() => props.bot.id);

  return (
    <Switch
      fallback={
        <SettingsRowsSkeleton
          label={t('botSchedule.loading')}
          count={5}
          control="none"
        />
      }
    >
      <Match when={source.automations.data()}>
        {(automations) => (
          <Show
            when={automations().own.length > 0}
            fallback={
              <div role="status" class="grid gap-1 py-8 text-center">
                <p class="text-sm font-medium text-ink">
                  {t('botSchedule.empty')}
                </p>
                <p class="text-sm text-ink-muted">
                  {t('botSchedule.emptyDescription')}
                </p>
              </div>
            }
          >
            <Ribbon {...props} automations={automations()} />
          </Show>
        )}
      </Match>
      <Match when={source.automations.status() === 'failed'}>
        <LoadFailed onRetry={() => source.automations.retry()} />
      </Match>
    </Switch>
  );
}
