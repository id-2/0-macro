import { formatLocale, t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button } from '@ui';
import { createEffect, createMemo, createSignal, For, Show } from 'solid-js';
import {
  SettingsCard,
  SettingsPage,
  SettingsRow,
  SettingsSection,
} from '../primitives';
import {
  ScopeOwnershipNotice,
  useAccountScope,
  useScopedDraft,
  useScopedQuery,
} from './AccountScopeContext';
import type { StoragePersonalSnapshot } from './types';
import { formatBytes } from './types';

const GIB = 1024 * 1024 * 1024;

export function StorageDrive() {
  const scope = useAccountScope();
  const isPersonalScope = () => scope.scopeKind() === 'personal';

  const query = useScopedQuery<StoragePersonalSnapshot>(
    () => 'storage-personal',
    (ctx) => scope.client().fetchStorage(ctx),
    { enabled: isPersonalScope }
  );

  const [consentedGiBDraft, setConsentedGiBDraft] = useScopedDraft(() => 0);
  const [simulateLeave, setSimulateLeave] = useScopedDraft(() => false);
  const [busy, setBusy] = createSignal(false);

  createEffect(() => {
    const loaded = query.data();
    if (!loaded) return;
    setConsentedGiBDraft(Math.round(loaded.consentedCapBytes / GIB));
  });

  const projectedDeficitBytes = createMemo(() => {
    const loaded = query.data();
    if (!loaded) return 0;
    const effectiveMyShare = simulateLeave()
      ? 0
      : Math.max(0, consentedGiBDraft()) * GIB;
    const projectedPool =
      loaded.teamBaseQuotaBytes +
      loaded.teamOtherMembersContributionBytes +
      effectiveMyShare;
    return Math.max(0, loaded.teamCurrentUsedBytes - projectedPool);
  });

  const handleSaveContribution = async () => {
    if (busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      const updated = await scope
        .client()
        .updateStorageContribution(
          req.context,
          Math.max(0, consentedGiBDraft()) * GIB
        );
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        query.mutateLocal(updated);
        setSimulateLeave(false);
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  const handleEmptyTrash = async () => {
    if (busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      const updated = await scope.client().emptyTrash(req.context);
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        query.mutateLocal(updated);
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  return (
    <SettingsPage
      title={t('roxAccount.storageTitle')}
      description={t('roxAccount.storageDescription')}
      signpost={<ScopeOwnershipNotice />}
    >
      <Show
        when={isPersonalScope()}
        fallback={
          <SettingsCard>
            <div class="p-4 text-sm text-ink-muted">
              {t('roxAccount.storagePersonalOnlyNotice')}
            </div>
          </SettingsCard>
        }
      >
        <Show when={query.loading()}>
          <div role="status" class="text-sm text-ink-muted">
            {t('roxAccount.statusLoading')}
          </div>
        </Show>

        <Show when={query.data()}>
          {(data) => (
            <>
              <SettingsSection
                title={t('roxAccount.storagePersonalSection')}
                description={
                  data().pilotPoolNote
                    ? t('roxAccount.overviewStoragePilotNote')
                    : undefined
                }
              >
                <SettingsCard>
                  <SettingsRow label={t('roxAccount.storageUsedPersonal')}>
                    <span class="text-sm font-medium text-ink">
                      {formatBytes(data().usedPersonalBytes, formatLocale())}
                    </span>
                  </SettingsRow>
                  <SettingsRow label={t('roxAccount.storageTrash')}>
                    <span class="text-sm text-ink-muted">
                      {formatBytes(data().trashBytes, formatLocale())}
                    </span>
                  </SettingsRow>
                  <SettingsRow label={t('roxAccount.storageUploadReserve')}>
                    <span class="text-sm text-ink-muted">
                      {formatBytes(data().uploadReserveBytes, formatLocale())}
                    </span>
                  </SettingsRow>
                  <SettingsRow label={t('roxAccount.storageTeamFromShare')}>
                    <span class="text-sm text-ink-muted">
                      {formatBytes(
                        data().teamUsedFromMyShareBytes,
                        formatLocale()
                      )}
                    </span>
                  </SettingsRow>
                  <SettingsRow label={t('roxAccount.storageFreeOfQuota')}>
                    <span class="text-sm font-medium text-ink">
                      {formatBytes(data().freeBytes, formatLocale())}
                    </span>
                  </SettingsRow>
                </SettingsCard>
              </SettingsSection>

              <SettingsSection
                title={t('roxAccount.storageContributionSection')}
                description={t('roxAccount.storageContributionDesc')}
              >
                <SettingsCard>
                  <SettingsRow
                    stackOnNarrow
                    label={t('roxAccount.storageContributionLabel')}
                  >
                    <div class="flex flex-wrap items-center gap-2">
                      <input
                        type="number"
                        min={0}
                        max={1024}
                        aria-label={t('roxAccount.storageContributionLabel')}
                        class="settings-input w-28"
                        value={consentedGiBDraft()}
                        onInput={(event) => {
                          setSimulateLeave(false);
                          setConsentedGiBDraft(
                            Number(event.currentTarget.value) || 0
                          );
                        }}
                      />
                      <span class="text-xs text-ink-muted">GB</span>
                      <Button
                        variant="primary"
                        size="sm"
                        disabled={busy()}
                        onClick={() =>
                          fireAndForget(
                            handleSaveContribution(),
                            'rox-storage-contribution'
                          )
                        }
                      >
                        {t('roxAccount.storageSaveContribution')}
                      </Button>
                      <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => setSimulateLeave((prev) => !prev)}
                      >
                        {t('roxAccount.storageSimulateLeave')}
                      </Button>
                    </div>
                  </SettingsRow>
                  <div
                    role="status"
                    class={
                      projectedDeficitBytes() > 0
                        ? 'border-t border-edge-muted bg-alert-bg px-4 py-2.5 text-xs text-alert-ink'
                        : 'border-t border-edge-muted px-4 py-2.5 text-xs text-ink-muted'
                    }
                  >
                    <span class="font-medium">
                      {t('roxAccount.storageContributionPreviewTitle')}:{' '}
                    </span>
                    {projectedDeficitBytes() > 0
                      ? t('roxAccount.storageContributionPreviewDeficit', {
                          deficit: formatBytes(
                            projectedDeficitBytes(),
                            formatLocale()
                          ),
                        })
                      : t('roxAccount.storageContributionPreviewSafe')}
                  </div>
                </SettingsCard>
              </SettingsSection>

              <SettingsSection title={t('roxAccount.storageLargeFilesSection')}>
                <SettingsCard>
                  <For
                    each={data().largeFiles}
                    fallback={
                      <SettingsRow
                        label={t('roxAccount.storageLargeFilesEmpty')}
                        muted
                      />
                    }
                  >
                    {(file) => (
                      <SettingsRow
                        label={file.name}
                        description={file.updatedAt}
                      >
                        <span class="text-sm text-ink-muted">
                          {formatBytes(file.sizeBytes, formatLocale())}
                        </span>
                      </SettingsRow>
                    )}
                  </For>
                </SettingsCard>
              </SettingsSection>

              <SettingsSection title={t('roxAccount.storageTrashSection')}>
                <SettingsCard>
                  <SettingsRow
                    label={t('roxAccount.storageTrash')}
                    description={formatBytes(data().trashBytes, formatLocale())}
                  >
                    <Button
                      variant="secondary"
                      size="sm"
                      disabled={busy() || data().trashBytes === 0}
                      onClick={() =>
                        fireAndForget(handleEmptyTrash(), 'rox-empty-trash')
                      }
                    >
                      {t('roxAccount.storageEmptyTrash')}
                    </Button>
                  </SettingsRow>
                </SettingsCard>
              </SettingsSection>
            </>
          )}
        </Show>
      </Show>
    </SettingsPage>
  );
}
