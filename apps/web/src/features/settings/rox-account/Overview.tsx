import { formatLocale, t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button, Dialog, Panel } from '@ui';
import { createSignal, For, Match, Show, Switch } from 'solid-js';
import { BotsRow } from '../../usage/components/bots-row';
import type { BotsToday } from '../../usage/core/bot-limit';
import { fetchBotsToday } from '../../usage/queries/bot-limit';
import {
  SettingsCard,
  SettingsPage,
  SettingsRow,
  SettingsSection,
} from '../primitives';
import {
  ScopeOwnershipNotice,
  useAccountScope,
  useScopedQuery,
} from './AccountScopeContext';
import type {
  AccountQuotasSnapshot,
  MailProvisionStatus,
  OverviewSnapshot,
} from './types';
import { formatBytes } from './types';

function mailStatusText(status: MailProvisionStatus): string {
  switch (status) {
    case 'reserved':
      return t('roxAccount.overviewMailStatusReserved');
    case 'inbound_ready_outbound_pending':
      return t('roxAccount.overviewMailStatusInboundReady');
    case 'send_ready':
      return t('roxAccount.overviewMailStatusSendReady');
    case 'setup_required':
      return t('roxAccount.overviewMailStatusSetupRequired');
  }
}

type LoadBots = (signal: AbortSignal) => Promise<BotsToday>;

function BotsLimit(props: { load: LoadBots }) {
  // Spend moves all day, so each opening reads it again rather than what the
  // scope kept from the last one.
  const openedAt = Date.now();
  const query = useScopedQuery<BotsToday>(
    () => `bots-today:${openedAt}`,
    (ctx) => props.load(ctx.signal)
  );

  return (
    <BotsRow
      today={query.data()}
      failed={query.error() !== undefined}
      onRetry={query.refetch}
    />
  );
}

export type OverviewProps = {
  onNavigateTab?: (
    tab:
      | 'Profile & Privacy'
      | 'Security & Devices'
      | 'Drive Storage'
      | 'Inference Keys'
      | 'Email'
  ) => void;
  /** Reads what the account's bots spent; the app's own services by default. */
  loadBots?: LoadBots;
};

export function Overview(props: OverviewProps) {
  const scope = useAccountScope();
  const [guestPreviewOpen, setGuestPreviewOpen] = createSignal(false);
  const [retrying, setRetrying] = createSignal(false);

  const overviewQuery = useScopedQuery<OverviewSnapshot>(
    () => 'overview',
    (ctx) => scope.client().fetchOverview(ctx)
  );

  const quotasQuery = useScopedQuery<AccountQuotasSnapshot>(
    () => 'account-quotas',
    async (ctx) => {
      const fn = scope.client().fetchAccountQuotas;
      if (!fn) {
        return {
          aiPaused: false,
          freeFallbackEnabled: false,
          freeFallbackModels: [],
          anyFallbackActive: false,
          pools: [],
        };
      }
      return fn(ctx);
    }
  );

  const handleRetryProvisioning = async () => {
    if (retrying()) return;
    setRetrying(true);
    const req = scope.beginScopedRequest();
    try {
      const updated = await scope.client().retryProvisioning(req.context);
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        overviewQuery.mutateLocal(updated);
      }
    } catch {
      overviewQuery.refetch();
    } finally {
      req.finish();
      setRetrying(false);
    }
  };

  return (
    <SettingsPage
      title={t('roxAccount.overviewTitle')}
      description={t('roxAccount.overviewDescription')}
      signpost={<ScopeOwnershipNotice />}
    >
      <Show when={overviewQuery.loading()}>
        <div role="status" class="text-sm text-ink-muted">
          {t('roxAccount.statusLoading')}
        </div>
      </Show>

      <Show when={overviewQuery.error()}>
        {(err) => (
          <SettingsCard>
            <div class="flex flex-col gap-3 p-4" role="alert">
              <div class="text-sm font-medium text-failure">
                {t('roxAccount.statusError')}: {err().message}
              </div>
              <div class="text-xs text-ink-muted">
                {t('roxAccount.referenceCodeLabel', {
                  code: err().referenceCode,
                })}
              </div>
              <div>
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() => overviewQuery.refetch()}
                >
                  {t('roxAccount.retrySafe')}
                </Button>
              </div>
            </div>
          </SettingsCard>
        )}
      </Show>

      <Show when={overviewQuery.data()}>
        {(data) => (
          <>
            <Show when={data().delayNotice}>
              {(notice) => (
                <SettingsCard>
                  <div
                    role="status"
                    class="flex flex-wrap items-center justify-between gap-3 bg-alert-bg p-4 text-alert-ink"
                  >
                    <div class="flex min-w-0 flex-col gap-1">
                      <span class="text-sm font-medium">
                        {t('roxAccount.overviewDelayBannerTitle')}
                      </span>
                      <span class="text-xs">{notice().reason}</span>
                      <span class="font-mono text-xs opacity-80">
                        {t('roxAccount.referenceCodeLabel', {
                          code: notice().referenceCode,
                        })}
                      </span>
                    </div>
                    <Button
                      variant="secondary"
                      size="sm"
                      disabled={retrying()}
                      onClick={() =>
                        fireAndForget(
                          handleRetryProvisioning(),
                          'rox-overview-retry'
                        )
                      }
                    >
                      {t('roxAccount.retrySafe')}
                    </Button>
                  </div>
                </SettingsCard>
              )}
            </Show>

            <SettingsSection
              title={t('roxAccount.overviewIdentitySection')}
              actions={
                <div class="flex flex-wrap items-center gap-2">
                  <Show when={data().needsSetup}>
                    <Button
                      variant="primary"
                      size="sm"
                      onClick={() =>
                        props.onNavigateTab?.('Security & Devices')
                      }
                    >
                      {t('roxAccount.overviewActionFinishSetup')}
                    </Button>
                  </Show>
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() => setGuestPreviewOpen(true)}
                  >
                    {t('roxAccount.overviewActionGuestView')}
                  </Button>
                </div>
              }
            >
              <SettingsCard>
                <SettingsRow
                  label={data().displayName}
                  description={`@${data().handle}`}
                >
                  <span class="rounded bg-edge-muted px-2 py-0.5 text-xs font-medium text-ink-muted">
                    {data().profileVisibility === 'public'
                      ? t('roxAccount.overviewProfilePublic')
                      : t('roxAccount.overviewProfilePrivate')}
                  </span>
                </SettingsRow>
                <SettingsRow label={t('roxAccount.overviewPasskeyLabel')}>
                  <span
                    class={
                      data().passkeyCount > 0
                        ? 'text-sm text-ink'
                        : 'text-sm font-medium text-failure'
                    }
                  >
                    {data().passkeyCount > 0
                      ? t('roxAccount.overviewPasskeyProtected', {
                          count: data().passkeyCount,
                        })
                      : t('roxAccount.overviewPasskeyMissing')}
                  </span>
                </SettingsRow>
                <SettingsRow
                  label={t('roxAccount.overviewMailboxLabel')}
                  description={data().roxEmail}
                >
                  <span class="text-sm text-ink-muted">
                    {mailStatusText(data().mailStatus)}
                  </span>
                </SettingsRow>
              </SettingsCard>
            </SettingsSection>

            <SettingsSection
              title={t('roxAccount.overviewStorageSection')}
              description={
                data().storage.pilotPoolNote
                  ? t('roxAccount.overviewStoragePilotNote')
                  : undefined
              }
            >
              <SettingsCard>
                <SettingsRow label={t('roxAccount.overviewStorageMyFiles')}>
                  <span class="text-sm font-medium text-ink">
                    {formatBytes(
                      data().storage.usedPersonalBytes,
                      formatLocale()
                    )}
                  </span>
                </SettingsRow>
                <SettingsRow label={t('roxAccount.overviewStorageTeamShare')}>
                  <span class="text-sm text-ink-muted">
                    {formatBytes(
                      data().storage.teamUsedFromMyShareBytes,
                      formatLocale()
                    )}
                  </span>
                </SettingsRow>
                <SettingsRow label={t('roxAccount.overviewStorageFree')}>
                  <span class="text-sm font-medium text-ink">
                    {formatBytes(data().storage.freeBytes, formatLocale())}
                  </span>
                </SettingsRow>
              </SettingsCard>
            </SettingsSection>

            <SettingsSection title={t('roxAccount.overviewModelsSection')}>
              <SettingsCard>
                <SettingsRow label={t('roxAccount.overviewModelKeyLabel')}>
                  <div class="flex flex-wrap items-center gap-2">
                    <Switch>
                      <Match
                        when={
                          data().inferenceKeySummary.state === 'ready_to_claim'
                        }
                      >
                        <span class="text-sm text-ink">
                          {t('roxAccount.overviewModelKeyReadyToClaim')}
                        </span>
                        <Button
                          variant="primary"
                          size="sm"
                          onClick={() =>
                            props.onNavigateTab?.('Inference Keys')
                          }
                        >
                          {t('roxAccount.overviewActionClaimFirstKey')}
                        </Button>
                      </Match>
                      <Match
                        when={data().inferenceKeySummary.state === 'active'}
                      >
                        <span class="text-sm text-ink">
                          {t('roxAccount.overviewModelKeyActive', {
                            count:
                              data().inferenceKeySummary.state === 'active'
                                ? (
                                    data().inferenceKeySummary as {
                                      state: 'active';
                                      activeCount: number;
                                    }
                                  ).activeCount
                                : 0,
                          })}
                        </span>
                      </Match>
                      <Match
                        when={
                          data().inferenceKeySummary.state === 'not_configured'
                        }
                      >
                        <span class="text-sm text-ink-muted">
                          {t('roxAccount.overviewModelKeyNotConfigured')}
                        </span>
                      </Match>
                    </Switch>
                  </div>
                </SettingsRow>
                <SettingsRow label={t('roxAccount.overviewNextResetLabel')}>
                  <span class="text-sm text-ink-muted">
                    {data().nextResetAt ?? t('roxAccount.noDataDash')}
                  </span>
                </SettingsRow>
                <BotsLimit load={props.loadBots ?? fetchBotsToday} />
                <Show when={quotasQuery.data()?.anyFallbackActive}>
                  <SettingsRow
                    label="Режим бесплатных моделей"
                    description="Лимит основного окна исчерпан — запросы временно обслуживаются бесплатными моделями без списания."
                  >
                    <span class="rounded bg-edge-muted px-2 py-0.5 text-xs font-medium text-ink">
                      Активен
                    </span>
                  </SettingsRow>
                </Show>
                <For each={quotasQuery.data()?.pools ?? []}>
                  {(pool) => (
                    <SettingsRow
                      label={pool.familyLabel}
                      description={`Окно: ${pool.windowKind}${pool.fallbackActive ? ' · активен резерв бесплатных моделей' : ''}`}
                    >
                      <span class="font-mono text-xs text-ink">
                        {pool.unit === 'usd'
                          ? `$${pool.remainingAmount.toFixed(2)} / $${pool.limitAmount.toFixed(2)}`
                          : `${pool.remainingAmount} / ${pool.limitAmount} ${pool.unit.toUpperCase()}`}
                      </span>
                    </SettingsRow>
                  )}
                </For>
              </SettingsCard>
            </SettingsSection>

            <Dialog
              open={guestPreviewOpen()}
              onOpenChange={setGuestPreviewOpen}
              position="center"
              class="w-120"
            >
              <Panel depth={2} class="rounded-xl text-ink">
                <Panel.Header class="px-5">
                  <Dialog.Title class="text-sm font-semibold">
                    {t('roxAccount.overviewGuestPreviewTitle')}
                  </Dialog.Title>
                </Panel.Header>
                <Panel.Body class="flex flex-col gap-3 p-5 text-sm">
                  <p class="text-ink-muted">
                    {t('roxAccount.overviewGuestPreviewSubtitle', {
                      handle: `@${data().handle}`,
                    })}
                  </p>
                  <Show
                    when={data().profileVisibility === 'public'}
                    fallback={
                      <div class="rounded-lg border border-edge-muted bg-ink/3 p-3 text-ink-muted">
                        {t('roxAccount.overviewGuestPreviewPrivateNotice')}
                      </div>
                    }
                  >
                    <div class="flex flex-col gap-1.5 rounded-lg border border-edge-muted bg-ink/3 p-3">
                      <div class="font-medium text-ink">
                        {data().displayName}
                      </div>
                      <div class="text-xs text-ink-muted">@{data().handle}</div>
                      <Show when={data().publicBio}>
                        {(bio) => <p class="text-sm text-ink">{bio()}</p>}
                      </Show>
                      <div class="text-xs text-ink-muted">
                        {data().showRoxEmail
                          ? data().roxEmail
                          : t('roxAccount.overviewGuestPreviewEmailHidden')}
                      </div>
                    </div>
                  </Show>
                  <p class="text-xs text-ink-extra-muted">
                    {t('roxAccount.overviewGuestPreviewNoSignInEmail')}
                  </p>
                  <div class="flex justify-end pt-2">
                    <Button
                      variant="secondary"
                      size="sm"
                      onClick={() => setGuestPreviewOpen(false)}
                    >
                      {t('roxAccount.close')}
                    </Button>
                  </div>
                </Panel.Body>
              </Panel>
            </Dialog>
          </>
        )}
      </Show>
    </SettingsPage>
  );
}
