import { formatLocale, type TranslationKey, t } from '@app/lib/i18n';
import type { ConsumedResource } from '@service-auth/generated/schemas/consumedResource';
import type { Consumption } from '@service-auth/generated/schemas/consumption';
import type { ConsumptionBreakdown as Breakdown } from '@service-auth/generated/schemas/consumptionBreakdown';
import type { MemberDisk } from '@service-auth/generated/schemas/memberDisk';
import { AiFeature } from '@service-cognition/generated/schemas/aiFeature';
import { Tabs } from '@ui';
import { createSignal, For, type JSX, Show } from 'solid-js';
import { browserUsd, costOf, isNothingUsed } from '../core/team-consumption';
import { compactNumber, diskText, UsageFigure } from './usage-figures';

/** What the running time of a bot's browser is recorded as, instead of a model. */
const BROWSER_TIME = 'cloudflare-browser-run';
const SMALLEST_SHOWN_USD = 0.01;

const FEATURE_NAMES: Record<AiFeature, TranslationKey> = {
  chat: 'teamConsumption.featureChat',
  memory: 'teamConsumption.featureMemory',
  automation: 'teamConsumption.featureAutomation',
  dynamic_completions_api: 'teamConsumption.featureDynamicCompletionsApi',
  chat_rename: 'teamConsumption.featureChatRename',
  call_summary: 'teamConsumption.featureCallSummary',
  channel_bot: 'teamConsumption.featureChannelBot',
  ai_projection: 'teamConsumption.featureAiProjection',
  ai_editing: 'teamConsumption.featureAiEditing',
  import: 'teamConsumption.featureImport',
  agent_session: 'teamConsumption.featureAgentSession',
  agent_repository_choice: 'teamConsumption.featureAgentRepositoryChoice',
  agent_mode_choice: 'teamConsumption.featureAgentModeChoice',
  agent_activity_summary: 'teamConsumption.featureAgentActivitySummary',
  dictation: 'teamConsumption.featureDictation',
  image_generation: 'teamConsumption.featureImageGeneration',
  email_focus: 'teamConsumption.featureEmailFocus',
  web_search: 'teamConsumption.featureWebSearch',
  message_translation: 'teamConsumption.featureMessageTranslation',
  non_billable_agent_session: 'teamConsumption.featureNonBillableAgentSession',
  routine_condition: 'teamConsumption.featureRoutineCondition',
  routine_code_upgrade: 'teamConsumption.featureRoutineCodeUpgrade',
  email_draft_reply: 'teamConsumption.featureEmailDraftReply',
  email_draft_reply_free: 'teamConsumption.featureEmailDraftReplyFree',
  bot_background: 'teamConsumption.featureBotBackground',
};

const isKnownFeature = (feature: string): feature is AiFeature =>
  Object.hasOwn(AiFeature, feature);

/** A feature added on the server later shows under its own name. */
const featureName = (feature: string) =>
  isKnownFeature(feature) ? t(FEATURE_NAMES[feature]) : feature;

const whole = (value: number) =>
  new Intl.NumberFormat(formatLocale()).format(value);

export function formatUsd(usd: number) {
  const money = new Intl.NumberFormat(formatLocale(), {
    style: 'currency',
    currency: 'USD',
  });
  // A real but tiny cost must not read as nothing.
  return usd > 0 && usd < SMALLEST_SHOWN_USD
    ? `< ${money.format(SMALLEST_SHOWN_USD)}`
    : money.format(usd);
}

/** The cost in one line. Missing prices are said beside it, never as $0. */
export function costText(used: Consumption) {
  const cost = costOf(used);
  return cost.kind === 'unknown'
    ? t('teamConsumption.costUnknown')
    : formatUsd(cost.usd);
}

const tokensText = (used: Consumption) =>
  compactNumber(used.inputTokens + used.outputTokens);

/** The three kinds of consumption and the cost, with what isn't known. */
function Totals(props: {
  used: Consumption;
  /** `former` is someone whose space no longer counts here. */
  disk: MemberDisk | null | undefined | 'former';
}) {
  const diskNow = () =>
    props.disk === 'former'
      ? t('teamConsumption.diskFormer')
      : diskText(props.disk);
  return (
    <dl class="grid grid-cols-[repeat(auto-fit,minmax(9.5rem,1fr))] gap-x-4 gap-y-3">
      <UsageFigure
        label={t('teamConsumption.cost')}
        value={costText(props.used)}
        detail={
          props.used.unpricedCalls > 0
            ? t('teamConsumption.costUnpriced', {
                count: props.used.unpricedCalls,
              })
            : undefined
        }
      />
      <UsageFigure
        label={t('teamConsumption.calls')}
        value={whole(props.used.calls)}
        detail={
          props.used.ownKeyCalls > 0
            ? t('teamConsumption.ownKey', {
                count: props.used.ownKeyCalls,
              })
            : undefined
        }
      />
      <UsageFigure
        label={t('teamConsumption.tokens')}
        value={tokensText(props.used)}
        detail={t('teamMembers.tokensDetail', {
          input: compactNumber(props.used.inputTokens),
          output: compactNumber(props.used.outputTokens),
          cached: compactNumber(props.used.cachedTokens),
        })}
      />
      <UsageFigure
        label={t('teamConsumption.compute')}
        value={formatUsd(browserUsd(props.used))}
        detail={t('teamConsumption.computeDetail')}
      />
      <UsageFigure label={t('teamConsumption.disk')} value={diskNow()} />
    </dl>
  );
}

function AmountCells(props: { used: Consumption }) {
  return (
    <>
      <td class="px-2 py-1.5 text-right tabular-nums">
        {whole(props.used.calls)}
      </td>
      <td class="px-2 py-1.5 text-right tabular-nums">
        {tokensText(props.used)}
        <Show when={props.used.audioMs > 0}>
          <div class="text-ink-muted">
            {t('teamConsumption.audio', {
              minutes: new Intl.NumberFormat(formatLocale(), {
                maximumFractionDigits: 1,
              }).format(props.used.audioMs / 60_000),
            })}
          </div>
        </Show>
      </td>
      <td class="py-1.5 pl-2 text-right tabular-nums">
        {costText(props.used)}
        <Show when={costOf(props.used).kind === 'partial'}>
          <div class="text-ink-muted">
            {t('teamConsumption.unpriced', {
              count: props.used.unpricedCalls,
            })}
          </div>
        </Show>
      </td>
    </>
  );
}

function AmountsTable<T extends { used: Consumption }>(props: {
  caption: string;
  first: string;
  rows: readonly T[];
  name: (row: T) => JSX.Element;
  total: Consumption;
}) {
  return (
    // A long period scrolls inside, by keyboard too, with its total in sight.
    <section
      class="max-h-80 overflow-auto overscroll-contain"
      aria-label={props.caption}
      tabIndex={0}
    >
      <table class="w-full border-collapse text-xs text-ink">
        <thead class="sticky top-0 bg-surface text-ink-muted">
          <tr>
            <th scope="col" class="py-1.5 pr-2 text-left font-normal">
              {props.first}
            </th>
            <th scope="col" class="px-2 py-1.5 text-right font-normal">
              {t('teamConsumption.calls')}
            </th>
            <th scope="col" class="px-2 py-1.5 text-right font-normal">
              {t('teamConsumption.tokens')}
            </th>
            <th scope="col" class="py-1.5 pl-2 text-right font-normal">
              {t('teamConsumption.cost')}
            </th>
          </tr>
        </thead>
        <tbody>
          <For each={props.rows}>
            {(row) => (
              <tr class="border-t border-edge-muted align-top">
                <th
                  scope="row"
                  class="py-1.5 pr-2 text-left font-normal wrap-anywhere"
                >
                  {props.name(row)}
                </th>
                <AmountCells used={row.used} />
              </tr>
            )}
          </For>
        </tbody>
        <tfoot class="sticky bottom-0 bg-surface">
          <tr class="border-t border-edge align-top font-medium">
            <th scope="row" class="py-1.5 pr-2 text-left font-medium">
              {t('teamConsumption.total')}
            </th>
            <AmountCells used={props.total} />
          </tr>
        </tfoot>
      </table>
    </section>
  );
}

const dayText = (day: string) =>
  new Intl.DateTimeFormat(formatLocale(), {
    day: 'numeric',
    month: 'short',
    year: 'numeric',
    timeZone: 'UTC',
  }).format(new Date(day));

function ResourceName(props: { resource: ConsumedResource }) {
  return (
    <>
      {featureName(props.resource.feature)}
      <div class="text-ink-muted">
        {props.resource.model === BROWSER_TIME
          ? t('teamConsumption.browser')
          : props.resource.model}
      </div>
    </>
  );
}

/** What a person or the whole team consumed, by day or by resource. */
export function ConsumptionBreakdown(props: {
  used: Breakdown;
  disk: MemberDisk | null | undefined | 'former';
}) {
  const [by, setBy] = createSignal<'day' | 'resource'>('day');
  return (
    <div class="flex w-full min-w-0 flex-col gap-3">
      <Totals used={props.used.total} disk={props.disk} />
      <Show
        when={!isNothingUsed(props.used.total)}
        fallback={
          <p class="text-xs text-ink-muted">{t('teamConsumption.nothing')}</p>
        }
      >
        <Tabs
          aria-label={t('teamConsumption.breakdown')}
          size="sm"
          value={by()}
          onChange={setBy}
          options={[
            { value: 'day', label: t('teamConsumption.byDay') },
            { value: 'resource', label: t('teamConsumption.byResource') },
          ]}
        />
        <Show
          when={by() === 'day'}
          fallback={
            <AmountsTable
              caption={t('teamConsumption.byResource')}
              first={t('teamConsumption.resource')}
              rows={props.used.resources}
              name={(row) => <ResourceName resource={row.resource} />}
              total={props.used.total}
            />
          }
        >
          <AmountsTable
            caption={t('teamConsumption.byDay')}
            first={t('teamConsumption.day')}
            rows={props.used.days}
            name={(row) => dayText(row.day)}
            total={props.used.total}
          />
        </Show>
      </Show>
    </div>
  );
}
