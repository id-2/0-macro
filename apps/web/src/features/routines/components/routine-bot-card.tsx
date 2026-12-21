import type { ActionType } from '@app/features/bot-profile/core/permissions';
import type {
  CostGuess,
  RunCosts,
} from '@app/features/bot-profile/schedule/automations';
import { formatMicros } from '@app/features/usage/core/bot-limit';
import { formatLocale, t } from '@app/lib/i18n';
import WarningIcon from '@icon/system/regular/warning-circle.svg';
import { Button, ToggleSwitch } from '@ui';
import { For, type JSX, Match, Show, Switch } from 'solid-js';
import type { DraftedKind } from '../core/dry-run';
import type { FrequencyLimit } from '../core/frequency';

/** What a run costs, as far as it is known. */
export type RunForecast =
  | { status: 'loading' | 'failed' }
  | {
      status: 'ready';
      /** From its latest completed runs; undefined before the first one. */
      costs?: RunCosts;
      /** Until then, by the owner's other automations; undefined without any. */
      guess?: CostGuess;
      /** The most one run may spend, where the limit could be read. */
      capMicros?: number;
    };

/** The types of action as the bot's permissions name them. */
const ACTION_KEYS = {
  read: 'botProfile.action_read',
  edit_workspace: 'botProfile.action_edit_workspace',
  send_email: 'botProfile.action_send_email',
  send_message: 'botProfile.action_send_message',
  change_calendar: 'botProfile.action_change_calendar',
  share_access: 'botProfile.action_share_access',
  manage_people: 'botProfile.action_manage_people',
  start_work: 'botProfile.action_start_work',
  use_connected_app: 'botProfile.action_use_connected_app',
  act_on_website: 'botProfile.action_act_on_website',
  change_settings: 'botProfile.action_change_settings',
} as const satisfies Record<ActionType, string>;

export function isActionType(type: string | undefined): type is ActionType {
  return type !== undefined && Object.hasOwn(ACTION_KEYS, type);
}

const amount = (micros: number) => formatMicros(micros, formatLocale());

function Row(props: { label: string; badge?: string; children: JSX.Element }) {
  return (
    <div class="grid min-w-0 gap-1">
      <dt class="flex flex-wrap items-center gap-2 text-xs text-ink-muted">
        {props.label}
        <Show when={props.badge}>
          {(badge) => (
            <span class="rounded-full bg-active px-2 py-0.5">{badge()}</span>
          )}
        </Show>
      </dt>
      <dd class="grid min-w-0 gap-1 text-sm break-words text-ink">
        {props.children}
      </dd>
    </div>
  );
}

function Forecast(props: { forecast: RunForecast; onRetry(): void }) {
  const ready = () =>
    props.forecast.status === 'ready' ? props.forecast : undefined;

  return (
    <Row
      label={t('routinesList.cost')}
      badge={
        ready() && !ready()?.costs ? t('routinesList.costEstimate') : undefined
      }
    >
      <Switch
        fallback={<span role="status">{t('routinesList.costLoading')}</span>}
      >
        <Match when={ready()?.costs}>
          {(costs) => (
            <>
              <span class="tabular-nums">
                {t('routinesList.costUsual', {
                  amount: amount(costs().medianMicros),
                })}
              </span>
              <span class="text-ink-muted">
                {t('routinesList.costRange', {
                  count: costs().samples,
                  lowest: amount(costs().lowestMicros),
                  highest: amount(costs().highestMicros),
                })}
              </span>
            </>
          )}
        </Match>
        <Match when={ready()}>
          {(found) => (
            <>
              <Show when={found().guess}>
                {(guess) => (
                  <>
                    <span class="tabular-nums">
                      {t('routinesList.costUsual', {
                        amount: amount(guess().micros),
                      })}
                    </span>
                    <span class="text-ink-muted">
                      {t('routinesList.costGuess', { count: guess().basis })}
                    </span>
                  </>
                )}
              </Show>
              <Show when={found().capMicros}>
                {(cap) => (
                  <span class="tabular-nums">
                    {t('routinesList.costAtMost', { amount: amount(cap()) })}
                  </span>
                )}
              </Show>
              <span class="text-ink-muted">
                {t('routinesList.costUnknown')}
              </span>
            </>
          )}
        </Match>
        <Match when={props.forecast.status === 'failed'}>
          <span role="alert" class="flex flex-wrap items-center gap-2">
            {t('routinesList.costFailed')}
            <Button variant="ghost" size="sm" onClick={() => props.onRetry()}>
              {t('common.retry')}
            </Button>
          </span>
        </Match>
      </Switch>
    </Row>
  );
}

function Actions(props: { actions: readonly DraftedKind[] | undefined }) {
  return (
    <Row label={t('routinesList.actions')}>
      <Show
        when={props.actions}
        fallback={
          <span class="text-ink-muted">{t('routinesList.actionsUnknown')}</span>
        }
      >
        {(actions) => (
          <Show
            when={actions().length > 0}
            fallback={<span>{t('routinesList.actionsNone')}</span>}
          >
            <ul class="grid min-w-0 gap-1">
              <For each={actions()}>
                {({ type, recipients, sites }) => (
                  <li class="min-w-0">
                    {isActionType(type)
                      ? t(ACTION_KEYS[type])
                      : t('routinesList.actionsAsked')}
                    <Show when={recipients.length > 0}>
                      <span class="block text-ink-muted">
                        {t('botProfile.requestTo', {
                          recipients: recipients.join(', '),
                        })}
                      </span>
                    </Show>
                    <Show when={sites?.join(', ')}>
                      {(opened) => (
                        <span class="block text-ink-muted">
                          {t('botProfile.requestSites', { sites: opened() })}
                        </span>
                      )}
                    </Show>
                  </li>
                )}
              </For>
            </ul>
          </Show>
        )}
      </Show>
    </Row>
  );
}

/**
 * What the owner should know about a bot's routine before turning it on, and
 * how it behaves once it is: its cost, whom it reaches, how often it can run.
 */
export function RoutineBotCard(props: {
  forecast: RunForecast;
  onRetryForecast(): void;
  /** What its trial showed; undefined without a trial of it as it is now. */
  actions: readonly DraftedKind[] | undefined;
  frequency: readonly FrequencyLimit[];
  /** Each sentence names another bot's routine that runs on the same event. */
  overlaps: readonly string[];
  /** The control that sets which routines stop first. */
  priority: JSX.Element;
  quiet: boolean;
  quietPending: boolean;
  onQuiet(quiet: boolean): void;
}) {
  return (
    <section
      aria-label={t('routinesList.about')}
      class="grid min-w-0 gap-4 rounded-xl border border-edge-muted px-4 py-3"
    >
      <For each={props.overlaps}>
        {(overlap) => (
          <p
            role="note"
            class="flex min-w-0 gap-2.5 rounded-lg bg-warning-bg px-3 py-2 text-sm text-ink"
          >
            <WarningIcon class="mt-0.5 size-4 shrink-0" />
            <span class="min-w-0 break-words">{overlap}</span>
          </p>
        )}
      </For>
      <dl class="grid min-w-0 gap-4">
        <Forecast
          forecast={props.forecast}
          onRetry={() => props.onRetryForecast()}
        />
        <Actions actions={props.actions} />
        <Row label={t('routinesList.frequency')}>
          <For each={props.frequency}>
            {(limit) => (
              <span>
                {t(`routinesList.frequency_${limit.kind}`, {
                  count: limit.count,
                })}
              </span>
            )}
          </For>
        </Row>
      </dl>
      <div class="flex min-w-0 flex-wrap gap-x-8 gap-y-4">
        {props.priority}
        <div class="grid min-w-0 flex-1 basis-56 content-start gap-1">
          <ToggleSwitch
            class="justify-self-start"
            label={t('routinesList.quiet')}
            labelClass="text-sm text-ink"
            checked={props.quiet}
            disabled={props.quietPending}
            onChange={(quiet) => props.onQuiet(quiet)}
          />
          <span class="text-xs text-ink-muted">
            {t('routinesList.quietDescription')}
          </span>
        </div>
      </div>
    </section>
  );
}
