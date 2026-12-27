import { SettingsSelect } from '@app/features/settings/components/settings-select';
import { formatMicros } from '@app/features/usage/core/bot-limit';
import { formatLocale, t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import CaretDownIcon from '@icon/system/regular/caret-down.svg';
import { cn } from '@ui';
import { createSignal, createUniqueId, For, Show } from 'solid-js';
import type { AutomationsSource } from '../context/bot-profile-context';
import type { Automation, AutomationPriority } from '../schedule/automations';
import type { AutomationSpendRow, SpendTotals } from './spend';

const PRIORITIES = [
  'normal',
  'important',
] as const satisfies readonly AutomationPriority[];

/** What a spend is made of, in the order it is read. */
const PARTS = [
  'calls',
  'inputTokens',
  'outputTokens',
  'cacheReadTokens',
  'cacheWriteTokens',
] as const satisfies readonly (keyof SpendTotals)[];

/** Chooses whether an automation stops early or late as the limit runs out. */
export function PrioritySelect(props: {
  automation: Automation;
  source: AutomationsSource;
}) {
  // What was just chosen, until the server's answer is read.
  const [chosen, setChosen] = createSignal<AutomationPriority>();
  const priority = () => chosen() ?? props.automation.priority;

  const change = async (id: string) => {
    const next = PRIORITIES.find((one) => one === id);
    if (!next || next === priority()) return;
    setChosen(next);
    const outcome = await props.source.setPriority(props.automation.id, next);
    setChosen(undefined);
    if (!outcome.ok) toast.failure(t('botProfile.saveFailed'));
  };

  return (
    <div class="grid min-w-0 content-start gap-1">
      <span class="text-xs text-ink-muted">{t('botSpend.priority')}</span>
      <SettingsSelect
        class="w-44 max-w-full"
        label={t('botSpend.priorityFor', { name: props.automation.name })}
        options={PRIORITIES.map((id) => ({
          id,
          name: t(`botSpend.priority_${id}`),
        }))}
        value={priority()}
        disabled={chosen() !== undefined}
        onChange={(id) => fireAndForget(change(id), 'bot-profile')}
      />
      <span class="text-xs text-ink-muted">
        {t(`botSpend.priority_${priority()}Description`)}
      </span>
    </div>
  );
}

/** What one automation spent: a row that opens to its calls and tokens, and
 *  to its priority. */
export function AutomationSpend(props: {
  row: AutomationSpendRow;
  source: AutomationsSource;
}) {
  const [open, setOpen] = createSignal(false);
  const panelId = createUniqueId();
  const number = (value: number) =>
    new Intl.NumberFormat(formatLocale()).format(value);

  return (
    <li class="min-w-0" data-spend={props.row.id}>
      <button
        type="button"
        aria-expanded={open()}
        aria-controls={panelId}
        class="flex min-h-11 w-full min-w-0 items-center gap-3 rounded-lg px-4 py-2 text-left outline-none focus-visible:outline-2 focus-visible:outline-accent not-touch:hover:bg-hover"
        onClick={() => setOpen(!open())}
      >
        <span class="grid min-w-0 flex-1 gap-0.5">
          <span class="truncate text-sm font-medium text-ink">
            {props.row.automation?.name ?? t('botSpend.deleted')}
          </span>
          <span class="truncate text-xs text-ink-muted">
            {props.row.runs > 0
              ? t('botSpend.runs', { count: props.row.runs })
              : t('botSpend.noRuns')}
          </span>
        </span>
        <span class="shrink-0 text-sm tabular-nums text-ink">
          {formatMicros(props.row.spend?.costMicros ?? 0, formatLocale())}
        </span>
        <CaretDownIcon
          class={cn(
            'size-3.5 shrink-0 text-ink-muted transition-[rotate] duration-200 motion-reduce:transition-none',
            open() && 'rotate-180'
          )}
        />
      </button>
      <Show when={open()}>
        <div
          id={panelId}
          class="flex min-w-0 flex-wrap justify-between gap-x-8 gap-y-3 px-4 pt-1 pb-3"
        >
          <Show when={props.row.spend}>
            {(spend) => (
              <dl class="grid min-w-0 flex-1 basis-56 content-start gap-1 text-sm">
                <For each={PARTS}>
                  {(part) => (
                    <div class="flex min-w-0 justify-between gap-3">
                      <dt class="text-ink-muted">{t(`botSpend.${part}`)}</dt>
                      <dd class="tabular-nums text-ink">
                        {number(spend()[part])}
                      </dd>
                    </div>
                  )}
                </For>
              </dl>
            )}
          </Show>
          <Show when={props.row.automation}>
            {(automation) => (
              <PrioritySelect automation={automation()} source={props.source} />
            )}
          </Show>
        </div>
      </Show>
    </li>
  );
}
