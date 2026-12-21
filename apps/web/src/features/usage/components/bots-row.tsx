import { SettingsRow } from '@app/features/settings/primitives';
import { formatLocale, t } from '@app/lib/i18n';
import { Button } from '@ui';
import { Skeleton } from '@ui/components/Skeleton';
import { Match, Switch } from 'solid-js';
import { type BotsToday, formatMicros, formatReset } from '../core/bot-limit';

/** What all of an account's bots spent today, what is left, and until when. */
export function BotsRow(props: {
  today?: BotsToday;
  failed: boolean;
  onRetry(): void;
}) {
  const money = (micros: number) => formatMicros(micros, formatLocale());
  const description = () => {
    if (props.today)
      return t('botSpend.accountRowDescription', {
        when: formatReset(
          props.today.resetsAt,
          props.today.timeZone,
          formatLocale()
        ),
      });
    return props.failed ? (
      <span role="alert">{t('botSpend.accountFailed')}</span>
    ) : undefined;
  };

  return (
    <SettingsRow label={t('botSpend.accountRow')} description={description()}>
      <Switch
        fallback={
          <Skeleton.Root label={t('botSpend.accountLoading')}>
            <Skeleton.Line size="sm" width={112} />
          </Skeleton.Root>
        }
      >
        <Match when={props.today}>
          {(today) => (
            <span class="grid text-sm tabular-nums">
              <span class="font-medium text-ink">
                {t('botSpend.accountSpent', {
                  spent: money(today().spentMicros),
                  limit: money(today().limitMicros),
                })}
              </span>
              <span class="text-ink-muted">
                {t('botSpend.accountLeft', {
                  amount: money(today().remainingMicros),
                })}
              </span>
            </span>
          )}
        </Match>
        <Match when={props.failed}>
          <Button size="sm" variant="ghost" onClick={() => props.onRetry()}>
            {t('common.retry')}
          </Button>
        </Match>
      </Switch>
    </SettingsRow>
  );
}
