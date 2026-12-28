import {
  formatCreditBalance,
  monthlyUsagePercent,
} from '@app/features/usage/core/usage';
import { formatLocale, t } from '@app/lib/i18n';
import type { AiUsageSnapshot } from '@service-auth/ai-billing-types';
import type { TeamUsage } from '@service-auth/generated/schemas/teamUsage';
import { Button, Skeleton } from '@ui';
import { Match, Show, Switch } from 'solid-js';
import { teamUsageTotals } from '../core/team-usage';
import { SettingsSection } from '../primitives';
import {
  formatUsageDay,
  UsageFigure,
  UsageFigures,
  UsagePeriod,
} from './usage-figures';

/** The allowance and credits the team shares. */
function BillingFigures(props: { billing: AiUsageSnapshot }) {
  const quota = () =>
    props.billing.unlimited
      ? t('teamMembers.quotaUnlimited')
      : new Intl.NumberFormat(formatLocale(), {
          style: 'percent',
          maximumFractionDigits: 0,
        }).format(
          monthlyUsagePercent(
            props.billing.used_cents,
            props.billing.included_cents
          ) / 100
        );
  return (
    <>
      <UsageFigure
        label={t('teamMembers.quota')}
        value={quota()}
        detail={
          props.billing.unlimited
            ? undefined
            : t('teamMembers.quotaResets', {
                date: formatUsageDay(props.billing.period_end),
              })
        }
      />
      <UsageFigure
        label={t('teamMembers.balance')}
        value={formatCreditBalance(props.billing.credit_balance_cents)}
        detail={t('teamMembers.balanceShared')}
      />
    </>
  );
}

/** What the whole team used, for its admins and owner. */
export function TeamUsageSection(props: {
  usage: TeamUsage | undefined;
  failed: boolean;
  onRetry: () => void;
  /** Undefined until known, `null` when the team shares no plan. */
  billing: AiUsageSnapshot | null | undefined;
}) {
  const totals = () => props.usage && teamUsageTotals(props.usage.members);
  return (
    <SettingsSection
      title={t('teamMembers.usageTitle')}
      description={t('teamMembers.usageDescription')}
    >
      <div class="flex flex-col gap-3">
        <Switch
          fallback={
            <Skeleton.Root label={t('teamMembers.statsLoading')}>
              <Skeleton.Box class="h-20 w-full" />
            </Skeleton.Root>
          }
        >
          <Match when={totals()}>
            {(team) => (
              <>
                <UsageFigures
                  figures={team()}
                  models={t('teamMembers.modelsPeople', {
                    count: team().peopleWithModels,
                    total: team().people,
                  })}
                >
                  <Show when={props.billing}>
                    {(billing) => <BillingFigures billing={billing()} />}
                  </Show>
                  <Show when={props.billing === null}>
                    <UsageFigure
                      label={t('teamMembers.quota')}
                      value={t('teamMembers.quotaNone')}
                    />
                  </Show>
                </UsageFigures>
                <Show when={props.usage}>
                  {(usage) => <UsagePeriod since={usage().since} />}
                </Show>
              </>
            )}
          </Match>
          <Match when={props.failed}>
            <div role="alert" class="flex flex-wrap items-center gap-2">
              <span class="text-sm text-ink">
                {t('teamMembers.statsFailed')}
              </span>
              <Button variant="ghost" size="sm" onClick={props.onRetry}>
                {t('teamMembers.retry')}
              </Button>
            </div>
          </Match>
        </Switch>
      </div>
    </SettingsSection>
  );
}
