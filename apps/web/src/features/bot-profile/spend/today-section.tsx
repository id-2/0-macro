import {
  SettingsCard,
  SettingsSection,
} from '@app/features/settings/primitives';
import { formatMicros, formatReset } from '@app/features/usage/core/bot-limit';
import { formatLocale, t } from '@app/lib/i18n';
import { cn } from '@ui';
import { createUniqueId, For, type JSX, Show } from 'solid-js';
import { match } from 'ts-pattern';
import type { Automation } from '../schedule/automations';
import { type SpendLimit, spendState, stoppedByLimit } from './spend';

const money = (micros: number) => formatMicros(micros, formatLocale());

/** At this share of the daily limit ordinary automations stop. */
const WARNING_PERCENT = 80;

function Meter(props: {
  label: string;
  spentMicros: number;
  /** Undefined when nothing limits it. */
  limitMicros?: number;
  /** Marks where the warning is. */
  warns?: boolean;
  children?: JSX.Element;
}) {
  const labelId = createUniqueId();
  const percent = () => {
    const limit = props.limitMicros;
    if (limit === undefined) return 0;
    return limit > 0 ? Math.min(100, (props.spentMicros / limit) * 100) : 100;
  };
  const amounts = () =>
    props.limitMicros === undefined
      ? `${money(props.spentMicros)} · ${t('botSpend.noCap')}`
      : t('botSpend.ofLimit', {
          spent: money(props.spentMicros),
          limit: money(props.limitMicros),
        });

  return (
    <div class="grid min-w-0 gap-2 px-4 py-3">
      <div class="flex min-w-0 flex-wrap items-baseline justify-between gap-x-3">
        <span id={labelId} class="text-sm font-medium text-ink">
          {props.label}
        </span>
        <span class="text-sm tabular-nums text-ink">{amounts()}</span>
      </div>
      <Show when={props.limitMicros !== undefined}>
        <div
          role="meter"
          aria-labelledby={labelId}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(percent())}
          aria-valuetext={amounts()}
          class="relative h-2 w-full overflow-hidden rounded-full bg-active"
        >
          <div
            class={cn(
              'h-full rounded-full',
              percent() >= 100
                ? 'bg-failure'
                : props.warns && percent() >= WARNING_PERCENT
                  ? 'bg-warning'
                  : 'bg-accent'
            )}
            style={{ width: `${percent()}%` }}
          />
          <Show when={props.warns}>
            <span
              class="absolute inset-y-0 w-0.5 bg-ink/50"
              style={{ left: `${WARNING_PERCENT}%` }}
            />
          </Show>
        </div>
      </Show>
      {props.children}
    </div>
  );
}

/** What a limit stopped, and until when. */
function StateNotice(props: {
  limit: SpendLimit;
  automations: readonly Automation[];
  zone: string;
}) {
  const when = () =>
    formatReset(props.limit.resetsAt, props.zone, formatLocale());
  const words = () =>
    match(spendState(props.limit))
      .with('normal', () => undefined)
      .with('warned', () => ({
        title: t('botSpend.state_warned'),
        text: t('botSpend.state_warnedDescription', { when: when() }),
      }))
      .with('exhausted', () => ({
        title: t('botSpend.state_exhausted'),
        text: t('botSpend.state_exhaustedDescription', { when: when() }),
      }))
      .with('over', () => ({
        title: t('botSpend.state_over'),
        text: t('botSpend.state_overDescription', {
          limit: money(props.limit.limitMicros),
          spent: money(props.limit.spentMicros),
          when: when(),
        }),
      }))
      .with('capReached', () => ({
        title: t('botSpend.state_capReached'),
        text: t('botSpend.state_capReachedDescription', { when: when() }),
      }))
      .exhaustive();
  const ownCap = () => spendState(props.limit) === 'capReached';
  const stopped = () => stoppedByLimit(props.automations);

  return (
    <Show when={words()}>
      {(state) => (
        <div
          role="status"
          class={cn(
            'grid min-w-0 gap-1 rounded-xl border border-edge px-4 py-3',
            spendState(props.limit) === 'warned'
              ? 'bg-warning-bg'
              : 'bg-failure-bg'
          )}
        >
          <p class="text-sm font-medium text-ink">{state().title}</p>
          <p class="text-sm text-ink">{state().text}</p>
          <Show when={!ownCap()}>
            <p class="text-sm text-ink-muted">{t('botSpend.whoRaises')}</p>
          </Show>
          <Show when={stopped().length > 0}>
            <p class="pt-1 text-sm font-medium text-ink">
              {t('botSpend.stopped')}
            </p>
            <ul class="list-disc pl-5 text-sm text-ink">
              <For each={stopped()}>
                {(automation) => <li>{automation.name}</li>}
              </For>
            </ul>
          </Show>
        </div>
      )}
    </Show>
  );
}

/** Today's spend against the bot's own cap and the limit all bots share. */
export function TodaySection(props: {
  limit: SpendLimit;
  automations: readonly Automation[];
  zone: string;
}) {
  return (
    <>
      <StateNotice
        limit={props.limit}
        automations={props.automations}
        zone={props.zone}
      />
      <SettingsSection
        title={t('botSpend.today')}
        description={t('botSpend.todayDescription')}
      >
        <SettingsCard>
          <Meter
            label={t('botSpend.thisBot')}
            spentMicros={props.limit.bot.spentMicros}
            limitMicros={props.limit.bot.caps.dailyMicros}
          />
          <Meter
            label={t('botSpend.allBots')}
            spentMicros={props.limit.spentMicros}
            limitMicros={props.limit.limitMicros}
            warns
          >
            <p class="flex flex-wrap justify-between gap-x-3 text-xs text-ink-muted">
              <span>
                {t('botSpend.left', {
                  amount: money(props.limit.remainingMicros),
                })}
                {' · '}
                {t('botSpend.resets', {
                  when: formatReset(
                    props.limit.resetsAt,
                    props.zone,
                    formatLocale()
                  ),
                })}
              </span>
              <span>{t('botSpend.meterWarning')}</span>
            </p>
          </Meter>
        </SettingsCard>
      </SettingsSection>
    </>
  );
}
