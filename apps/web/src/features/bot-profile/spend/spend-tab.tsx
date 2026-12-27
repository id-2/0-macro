import {
  SettingsCard,
  SettingsSection,
} from '@app/features/settings/primitives';
import { formatMicros } from '@app/features/usage/core/bot-limit';
import { formatLocale, t } from '@app/lib/i18n';
import { Key } from '@solid-primitives/keyed';
import { Tabs } from '@ui';
import { createMemo, createSignal, Show } from 'solid-js';
import { EmptyLine, Loaded } from '../components/loaded';
import {
  type AutomationsSource,
  useBotProfile,
} from '../context/bot-profile-context';
import type { ProfileTabProps } from '../views/shared/tabs';
import { AutomationSpend } from './automation-row';
import { CapsSection } from './caps-section';
import {
  backgroundTotal,
  SPEND_PERIODS,
  type SpendPeriod,
  type SpendReport,
  spendRows,
} from './spend';
import { TodaySection } from './today-section';

function AutomationList(props: {
  report: SpendReport;
  source: AutomationsSource;
}) {
  const read = () => props.source.automations;
  const total = () => backgroundTotal(props.report);
  // Without the automations' names the amounts are still worth showing.
  const rows = createMemo(() =>
    spendRows(props.report, read().data()?.own ?? [])
  );

  return (
    <>
      <Show
        when={total() > 0}
        fallback={
          <div role="status" class="grid gap-1 py-2">
            <p class="text-sm font-medium text-ink">{t('botSpend.empty')}</p>
            <p class="text-sm text-ink-muted">
              {t('botSpend.emptyDescription')}
            </p>
          </div>
        }
      >
        <p class="flex justify-between gap-3 text-sm font-medium text-ink">
          <span>{t('botSpend.total')}</span>
          <span class="tabular-nums">
            {formatMicros(total(), formatLocale())}
          </span>
        </p>
      </Show>
      <Show when={rows().length > 0}>
        <SettingsCard>
          <ul class="grid min-w-0">
            <Key each={rows()} by="id">
              {(row) => <AutomationSpend row={row()} source={props.source} />}
            </Key>
          </ul>
        </SettingsCard>
      </Show>
      <Show when={rows().length === 0 && read().status() === 'ready'}>
        <EmptyLine>{t('botSpend.noAutomations')}</EmptyLine>
      </Show>
    </>
  );
}

/** Today against the limits, what each automation cost, and the bot's caps. */
export function SpendTab(props: ProfileTabProps) {
  const { capabilities } = useBotProfile();
  const botId = () => props.bot.id;
  const [period, setPeriod] = createSignal<SpendPeriod>(1);
  const source = capabilities.spend(botId, period);
  const automations = capabilities.automations(botId);
  const zone = capabilities.timeZone();
  const choose = (value: string) => {
    const next = SPEND_PERIODS.find((days) => String(days) === value);
    if (next) setPeriod(next);
  };

  return (
    <>
      <Loaded read={source.limit} label={t('botSpend.loading')} rows={3}>
        {(limit) => (
          <TodaySection
            limit={limit()}
            automations={automations.automations.data()?.own ?? []}
            zone={zone()}
          />
        )}
      </Loaded>

      <SettingsSection
        title={t('botSpend.automations')}
        actions={
          <Tabs
            aria-label={t('botSpend.period')}
            size="sm"
            touch="pills"
            options={SPEND_PERIODS.map((days) => ({
              value: String(days),
              label: t(`botSpend.period_${days}`),
            }))}
            value={String(period())}
            onChange={choose}
          />
        }
      >
        <Loaded
          read={source.report}
          label={t('botSpend.automationsLoading')}
          rows={3}
        >
          {(report) => (
            <AutomationList report={report()} source={automations} />
          )}
        </Loaded>
      </SettingsSection>

      <Show when={source.limit.data()}>
        {(limit) => <CapsSection limit={limit()} source={source} />}
      </Show>
    </>
  );
}
