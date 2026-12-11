import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button } from '@ui';
import { createSignal, For, Show } from 'solid-js';
import { SettingsCard, SettingsRow, SettingsSection } from '../primitives';
import { useOptionalAccountScope, useScopedQuery } from './AccountScopeContext';
import type { RoxMailSnapshot } from './types';

function inboundLabel(status: RoxMailSnapshot['inboundStatus']): string {
  switch (status) {
    case 'working':
      return t('roxAccount.mailStatusWorking');
    case 'reserved':
      return t('roxAccount.mailStatusReserved');
    case 'setup_required':
      return t('roxAccount.mailStatusNeedsSetup');
  }
}

function outboundLabel(status: RoxMailSnapshot['outboundStatus']): string {
  switch (status) {
    case 'working':
      return t('roxAccount.mailStatusWorking');
    case 'configuring':
      return t('roxAccount.mailStatusConfiguring');
    case 'setup_required':
      return t('roxAccount.mailStatusNeedsSetup');
  }
}

export type RoxMailProps = {
  onOpenInbox?: () => void;
};

/**
 * Rox Mail delivery status section integrated into Email settings.
 * Gracefully returns null if mounted outside `AccountScopeProvider`.
 */
export function RoxMail(props: RoxMailProps) {
  const scope = useOptionalAccountScope();
  if (!scope) return null;

  return <RoxMailInner onOpenInbox={props.onOpenInbox} />;
}

function RoxMailInner(props: RoxMailProps) {
  const scope = useOptionalAccountScope();
  if (!scope) return null;

  const query = useScopedQuery<RoxMailSnapshot>(
    () => 'rox-mail',
    (ctx) => scope.client().fetchRoxMail(ctx)
  );
  const [busy, setBusy] = createSignal(false);

  const handlePrimaryChange = async (address: string) => {
    if (busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      const updated = await scope
        .client()
        .setPrimarySender(req.context, address);
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        query.mutateLocal(updated);
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  const handleRetry = async () => {
    if (busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      const updated = await scope.client().retryRoxMail(req.context);
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        query.mutateLocal(updated);
      }
    } catch {
      query.refetch();
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  return (
    <SettingsSection
      title={t('roxAccount.mailSectionTitle')}
      description={t('roxAccount.mailSectionDesc')}
      actions={
        <div class="flex flex-wrap items-center gap-2">
          <Button
            variant="secondary"
            size="sm"
            onClick={() => props.onOpenInbox?.()}
          >
            {t('roxAccount.mailOpenInbox')}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy()}
            onClick={() => fireAndForget(handleRetry(), 'rox-mail-retry')}
          >
            {t('roxAccount.mailReconnectRetry')}
          </Button>
        </div>
      }
    >
      <Show when={query.loading()}>
        <div role="status" class="text-sm text-ink-muted">
          {t('roxAccount.statusLoading')}
        </div>
      </Show>

      <Show when={query.error()}>
        {(err) => (
          <SettingsCard>
            <div class="flex flex-col gap-2 p-4" role="alert">
              <span class="text-sm text-failure">{err().message}</span>
              <span class="font-mono text-xs text-ink-muted">
                {t('roxAccount.referenceCodeLabel', {
                  code: err().referenceCode,
                })}
              </span>
            </div>
          </SettingsCard>
        )}
      </Show>

      <Show when={query.data()}>
        {(data) => {
          const senderOptions = () => [
            data().roxAddress,
            ...data().externalInboxes.map((box) => box.address),
          ];

          return (
            <SettingsCard>
              <SettingsRow
                label={t('roxAccount.mailAddressLabel')}
                description={data().roxAddress}
              >
                <Show when={data().forwardingOnly}>
                  <span class="rounded bg-alert-bg px-2 py-0.5 text-xs font-medium text-alert-ink">
                    {t('roxAccount.mailModeForwardingOnly')}
                  </span>
                </Show>
              </SettingsRow>
              <SettingsRow label={t('roxAccount.mailInboundLabel')}>
                <span class="text-sm text-ink">
                  {inboundLabel(data().inboundStatus)}
                </span>
              </SettingsRow>
              <SettingsRow label={t('roxAccount.mailOutboundLabel')}>
                <span class="text-sm text-ink">
                  {outboundLabel(data().outboundStatus)}
                </span>
              </SettingsRow>
              <Show when={data().errorReferenceCode}>
                {(code) => (
                  <div
                    role="alert"
                    class="border-t border-edge-muted bg-alert-bg px-4 py-2 text-xs text-alert-ink"
                  >
                    {t('roxAccount.referenceCodeLabel', { code: code() })}
                  </div>
                )}
              </Show>
              <SettingsRow
                stackOnNarrow
                label={t('roxAccount.mailPrimarySenderLabel')}
              >
                <select
                  aria-label={t('roxAccount.mailPrimarySenderLabel')}
                  class="settings-input w-64 max-w-full"
                  disabled={busy()}
                  value={data().primarySender}
                  onChange={(event) =>
                    fireAndForget(
                      handlePrimaryChange(event.currentTarget.value),
                      'rox-mail-primary-sender'
                    )
                  }
                >
                  <For each={senderOptions()}>
                    {(addr) => <option value={addr}>{addr}</option>}
                  </For>
                </select>
              </SettingsRow>
              <SettingsRow
                stackOnNarrow
                align="start"
                label={t('roxAccount.mailExternalInboxesLabel')}
              >
                <Show
                  when={data().externalInboxes.length > 0}
                  fallback={
                    <span class="text-xs text-ink-muted">
                      {t('roxAccount.mailNoExternalInboxes')}
                    </span>
                  }
                >
                  <div class="flex flex-col gap-1 text-right text-xs">
                    <For each={data().externalInboxes}>
                      {(box) => (
                        <div class="flex items-center justify-end gap-2">
                          <span class="text-ink">{box.address}</span>
                          <span class="rounded bg-edge-muted px-1.5 py-0.5 text-[10px] uppercase text-ink-muted">
                            {box.provider}
                          </span>
                        </div>
                      )}
                    </For>
                  </div>
                </Show>
              </SettingsRow>
            </SettingsCard>
          );
        }}
      </Show>
    </SettingsSection>
  );
}
