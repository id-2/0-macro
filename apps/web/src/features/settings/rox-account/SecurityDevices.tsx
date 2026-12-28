import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button } from '@ui';
import { createSignal, For, Show } from 'solid-js';
import {
  SettingsCard,
  SettingsPage,
  SettingsRow,
  SettingsSection,
} from '../primitives';
import {
  useAccountScope,
  useScopedDraft,
  useScopedQuery,
} from './AccountScopeContext';
import {
  formatSecurityDate,
  sessionDescription,
  sessionTitle,
} from './session-display';
import type { SecurityDevicesSnapshot } from './types';

export function SecurityDevices() {
  const scope = useAccountScope();
  const query = useScopedQuery<SecurityDevicesSnapshot>(
    () => 'security-devices',
    (ctx) => scope.client().fetchSecurityDevices(ctx)
  );

  const [newPasskeyName, setNewPasskeyName] = useScopedDraft(() => '');
  const [renamingId, setRenamingId] = useScopedDraft<string | null>(() => null);
  const [renameDraft, setRenameDraft] = useScopedDraft(() => '');
  const [busy, setBusy] = createSignal(false);
  const [addFailed, setAddFailed] = useScopedDraft(() => false);

  const handleAddPasskey = async () => {
    const label = newPasskeyName().trim() || 'Backup Passkey';
    if (busy()) return;
    const current = query.data();
    if (!current?.externalSignInEmail) {
      setAddFailed(true);
      return;
    }
    setBusy(true);
    setAddFailed(false);
    const req = scope.beginScopedRequest();
    const isCurrent = () =>
      !req.context.signal.aborted && scope.scopeEpoch() === req.epoch;
    try {
      const updated = await scope
        .client()
        .addPasskey(req.context, label, current.externalSignInEmail);
      if (isCurrent()) {
        if (updated.accountId !== current.accountId) {
          throw new Error('Security account changed');
        }
        query.mutateLocal(updated);
        setNewPasskeyName('');
      }
    } catch {
      if (isCurrent()) {
        setAddFailed(true);
        query.refetch();
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  const handleRenamePasskey = async (passkeyId: string) => {
    const next = renameDraft().trim();
    if (!next || busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      await scope.client().renamePasskey(req.context, passkeyId, next);
      const current = query.data();
      if (
        current &&
        !req.context.signal.aborted &&
        scope.scopeEpoch() === req.epoch
      ) {
        query.mutateLocal({
          ...current,
          passkeys: current.passkeys.map((pk) =>
            pk.id === passkeyId ? { ...pk, name: next } : pk
          ),
        });
        setRenamingId(null);
        setRenameDraft('');
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  const handleRevokePasskey = async (passkeyId: string) => {
    const current = query.data();
    if (!current || current.passkeys.length <= 1 || busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      await scope.client().revokePasskey(req.context, passkeyId);
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        query.mutateLocal({
          ...current,
          passkeys: current.passkeys.filter((pk) => pk.id !== passkeyId),
        });
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  const handleRevokeSession = async (sessionId: string) => {
    const current = query.data();
    if (!current || busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      await scope.client().revokeSession(req.context, sessionId);
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        query.mutateLocal({
          ...current,
          sessions: current.sessions.filter((s) => s.id !== sessionId),
        });
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  const handleRevokeOtherSessions = async () => {
    const current = query.data();
    if (!current || busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      await scope.client().revokeOtherSessions(req.context);
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        query.mutateLocal({
          ...current,
          sessions: current.sessions.filter((s) => s.current),
        });
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  return (
    <SettingsPage
      title={t('roxAccount.securityTitle')}
      description={t('roxAccount.securityDescription')}
    >
      <Show when={query.loading()}>
        <div role="status" class="text-sm text-ink-muted">
          {t('roxAccount.statusLoading')}
        </div>
      </Show>

      <Show when={query.error()}>
        <SettingsCard>
          <div role="alert" class="flex items-center gap-3 p-4">
            <span>{t('roxAccount.statusError')}</span>
            <Button
              variant="secondary"
              size="sm"
              onClick={() => query.refetch()}
            >
              {t('roxAccount.retrySafe')}
            </Button>
          </div>
        </SettingsCard>
      </Show>

      <Show when={query.data()}>
        {(data) => {
          const isLastPasskey = () => data().passkeys.length <= 1;

          return (
            <>
              <SettingsSection title={t('roxAccount.securitySignInSection')}>
                <SettingsCard>
                  <SettingsRow
                    label={t('roxAccount.securitySignInEmailLabel')}
                    description={t('roxAccount.securitySignInEmailDesc')}
                  >
                    <span class="ph-no-capture text-sm font-medium text-ink">
                      {data().externalSignInEmail}
                    </span>
                  </SettingsRow>
                </SettingsCard>
              </SettingsSection>

              <SettingsSection title={t('roxAccount.securityPasskeysSection')}>
                <SettingsCard>
                  <SettingsRow
                    stackOnNarrow
                    label={t('roxAccount.securityAddPasskey')}
                  >
                    <div class="flex min-w-0 flex-wrap items-center gap-2">
                      <input
                        type="text"
                        aria-label={t('roxAccount.securityAddPasskey')}
                        placeholder="MacBook Touch ID"
                        class="settings-input w-52 max-w-full"
                        value={newPasskeyName()}
                        onInput={(event) =>
                          setNewPasskeyName(event.currentTarget.value)
                        }
                      />
                      <Button
                        variant="primary"
                        size="sm"
                        disabled={busy()}
                        onClick={() =>
                          fireAndForget(handleAddPasskey(), 'rox-add-passkey')
                        }
                      >
                        {t('roxAccount.securityAddPasskey')}
                      </Button>
                    </div>
                  </SettingsRow>
                  <Show when={addFailed()}>
                    <p role="alert" class="px-4 py-2 text-sm text-ink">
                      {t('roxAccount.securityAddPasskeyFailed')}
                    </p>
                  </Show>

                  <For each={data().passkeys}>
                    {(passkey) => (
                      <SettingsRow
                        stackOnNarrow
                        label={
                          <Show
                            when={renamingId() === passkey.id}
                            fallback={passkey.name}
                          >
                            <div class="flex flex-wrap items-center gap-2">
                              <input
                                type="text"
                                aria-label={t(
                                  'roxAccount.securityRenamePasskey'
                                )}
                                class="settings-input w-48 max-w-full"
                                value={renameDraft()}
                                onInput={(event) =>
                                  setRenameDraft(event.currentTarget.value)
                                }
                              />
                              <Button
                                variant="secondary"
                                size="sm"
                                onClick={() =>
                                  fireAndForget(
                                    handleRenamePasskey(passkey.id),
                                    'rox-rename-passkey'
                                  )
                                }
                              >
                                {t('roxAccount.save')}
                              </Button>
                              <Button
                                variant="ghost"
                                size="sm"
                                onClick={() => {
                                  setRenamingId(null);
                                  setRenameDraft('');
                                }}
                              >
                                {t('roxAccount.cancel')}
                              </Button>
                            </div>
                          </Show>
                        }
                        description={
                          passkey.lastUsedAt
                            ? t('roxAccount.securityPasskeyLastUsed', {
                                date: formatSecurityDate(passkey.lastUsedAt),
                              })
                            : t('roxAccount.securityPasskeyNeverUsed')
                        }
                      >
                        <div class="flex flex-wrap items-center gap-2">
                          <Button
                            variant="ghost"
                            size="sm"
                            onClick={() => {
                              setRenamingId(passkey.id);
                              setRenameDraft(passkey.name);
                            }}
                          >
                            {t('roxAccount.securityRenamePasskey')}
                          </Button>
                          <Button
                            variant="danger"
                            size="sm"
                            disabled={isLastPasskey() || busy()}
                            title={
                              isLastPasskey()
                                ? t('roxAccount.securityLastPasskeyGuard')
                                : undefined
                            }
                            onClick={() =>
                              fireAndForget(
                                handleRevokePasskey(passkey.id),
                                'rox-revoke-passkey'
                              )
                            }
                          >
                            {t('roxAccount.securityRevokePasskey')}
                          </Button>
                        </div>
                      </SettingsRow>
                    )}
                  </For>

                  <Show when={isLastPasskey()}>
                    <div
                      role="note"
                      class="border-t border-edge-muted px-4 py-2.5 text-xs text-ink-muted"
                    >
                      {t('roxAccount.securityLastPasskeyGuard')}
                    </div>
                  </Show>
                </SettingsCard>
              </SettingsSection>

              <SettingsSection
                title={t('roxAccount.securitySessionsSection')}
                actions={
                  <Show
                    when={data().sessions.some((session) => !session.current)}
                  >
                    <Button
                      variant="secondary"
                      size="sm"
                      disabled={busy()}
                      onClick={() =>
                        fireAndForget(
                          handleRevokeOtherSessions(),
                          'rox-revoke-other-sessions'
                        )
                      }
                    >
                      {t('roxAccount.securityRevokeOtherSessions')}
                    </Button>
                  </Show>
                }
              >
                <SettingsCard>
                  <For each={data().sessions}>
                    {(session) => (
                      <SettingsRow
                        stackOnNarrow
                        label={sessionTitle(session)}
                        description={sessionDescription(session)}
                      >
                        <Show
                          when={!session.current}
                          fallback={
                            <span class="rounded bg-edge-muted px-2 py-0.5 text-xs font-medium text-ink-muted">
                              {t('roxAccount.securitySessionCurrent')}
                            </span>
                          }
                        >
                          <Button
                            variant="ghost"
                            size="sm"
                            disabled={busy()}
                            onClick={() =>
                              fireAndForget(
                                handleRevokeSession(session.id),
                                'rox-revoke-session'
                              )
                            }
                          >
                            {t('roxAccount.securityRevokeSession')}
                          </Button>
                        </Show>
                      </SettingsRow>
                    )}
                  </For>
                </SettingsCard>
              </SettingsSection>

              <SettingsSection title={t('roxAccount.securityRecoverySection')}>
                <SettingsCard>
                  <SettingsRow
                    label={
                      data().passkeys.length >= 2
                        ? t('roxAccount.securityRecoveryReady')
                        : t('roxAccount.securityRecoveryNeedsBackup')
                    }
                    description={t('roxAccount.securityRecoveryDesc')}
                  />
                </SettingsCard>
              </SettingsSection>
            </>
          );
        }}
      </Show>
    </SettingsPage>
  );
}
