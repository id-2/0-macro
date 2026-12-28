import { t } from '@app/lib/i18n';

/** What a Slack connection is read for, shown before the user connects it. */
export function SlackAccessSummary() {
  return (
    <section
      class="space-y-2 rounded-2xl bg-ink/3 px-3 py-3 text-xs"
      aria-label={t('connectorImport.accessTitle')}
    >
      <h3 class="text-sm font-medium text-ink">
        {t('connectorImport.accessTitle')}
      </h3>
      <dl class="grid gap-x-3 gap-y-1.5 @min-[24rem]:grid-cols-[8.5rem_1fr]">
        <dt class="text-ink">{t('connectorImport.accessReads')}</dt>
        <dd class="text-ink-muted">
          {t('connectorImport.accessReadsDetails')}
        </dd>
        <dt class="text-ink">{t('connectorImport.accessCreates')}</dt>
        <dd class="text-ink-muted">
          {t('connectorImport.accessCreatesDetails')}
        </dd>
        <dt class="text-ink">{t('connectorImport.accessLeaves')}</dt>
        <dd class="text-ink-muted">
          {t('connectorImport.accessLeavesDetails')}
        </dd>
      </dl>
      <p class="text-ink-muted">{t('connectorImport.accessConsent')}</p>
    </section>
  );
}
