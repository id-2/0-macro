import { formatLocale, t } from '@app/lib/i18n';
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
  ScopeOwnershipNotice,
  useAccountScope,
  useScopedDraft,
  useScopedQuery,
} from './AccountScopeContext';
import type { TeamWorkspaceSnapshot } from './types';
import { formatBytes, projectSafeTeamWorkspace } from './types';

export function TeamWorkspace() {
  const scope = useAccountScope();
  const activeTeam = () => scope.activeTeam();
  const hasTeam = () => Boolean(activeTeam());

  const query = useScopedQuery<TeamWorkspaceSnapshot | null>(
    () => `team-workspace:${activeTeam()?.id ?? 'none'}`,
    async (ctx) => {
      const raw = await scope.client().fetchTeamWorkspace({
        ...ctx,
        teamId: activeTeam()?.id,
      });
      return raw ? projectSafeTeamWorkspace(raw) : null;
    },
    { enabled: hasTeam }
  );

  const [createName, setCreateName] = useScopedDraft(() => '');
  const [createHandle, setCreateHandle] = useScopedDraft(() => '');
  const [joinInvite, setJoinInvite] = useScopedDraft(() => '');
  const [copiedInvite, setCopiedInvite] = createSignal(false);
  const [busy, setBusy] = createSignal(false);

  const handleCreateTeam = async () => {
    const name = createName().trim();
    const handle = createHandle().trim();
    if (!name || !handle || busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      const created = await scope
        .client()
        .createTeam(req.context, { name, handle });
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        query.mutateLocal(projectSafeTeamWorkspace(created));
        setCreateName('');
        setCreateHandle('');
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  const handleJoinTeam = async () => {
    const code = joinInvite().trim();
    if (!code || busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      const joined = await scope.client().joinTeam(req.context, code);
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        query.mutateLocal(projectSafeTeamWorkspace(joined));
        setJoinInvite('');
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  const handleApplication = async (
    applicationId: string,
    decision: 'approve' | 'reject'
  ) => {
    if (busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      const updated = await scope
        .client()
        .reviewJoinApplication(
          { ...req.context, teamId: activeTeam()?.id },
          applicationId,
          decision
        );
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        query.mutateLocal(projectSafeTeamWorkspace(updated));
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  return (
    <SettingsPage
      title={t('roxAccount.teamWorkspaceTitle')}
      description={t('roxAccount.teamWorkspaceDescription')}
      signpost={<ScopeOwnershipNotice />}
    >
      <Show
        when={hasTeam()}
        fallback={
          <SettingsSection
            title={t('roxAccount.teamWorkspaceNoTeamTitle')}
            description={t('roxAccount.teamWorkspaceNoTeamDesc')}
          >
            <SettingsCard>
              <SettingsRow
                stackOnNarrow
                align="start"
                label={t('roxAccount.scopeCreateTeam')}
              >
                <form
                  class="flex flex-wrap items-center gap-2"
                  onSubmit={(event) => {
                    event.preventDefault();
                    fireAndForget(handleCreateTeam(), 'rox-create-team');
                  }}
                >
                  <input
                    type="text"
                    aria-label={t(
                      'roxAccount.teamWorkspaceCreateNamePlaceholder'
                    )}
                    placeholder={t(
                      'roxAccount.teamWorkspaceCreateNamePlaceholder'
                    )}
                    class="settings-input w-44"
                    value={createName()}
                    onInput={(event) =>
                      setCreateName(event.currentTarget.value)
                    }
                  />
                  <input
                    type="text"
                    aria-label={t(
                      'roxAccount.teamWorkspaceCreateHandlePlaceholder'
                    )}
                    placeholder={t(
                      'roxAccount.teamWorkspaceCreateHandlePlaceholder'
                    )}
                    class="settings-input w-40"
                    value={createHandle()}
                    onInput={(event) =>
                      setCreateHandle(event.currentTarget.value)
                    }
                  />
                  <Button
                    type="submit"
                    variant="primary"
                    size="sm"
                    disabled={
                      busy() || !createName().trim() || !createHandle().trim()
                    }
                  >
                    {t('roxAccount.scopeCreateTeam')}
                  </Button>
                </form>
              </SettingsRow>
              <SettingsRow
                stackOnNarrow
                align="start"
                label={t('roxAccount.scopeJoinTeam')}
              >
                <form
                  class="flex flex-wrap items-center gap-2"
                  onSubmit={(event) => {
                    event.preventDefault();
                    fireAndForget(handleJoinTeam(), 'rox-join-team');
                  }}
                >
                  <input
                    type="text"
                    aria-label={t(
                      'roxAccount.teamWorkspaceJoinCodePlaceholder'
                    )}
                    placeholder={t(
                      'roxAccount.teamWorkspaceJoinCodePlaceholder'
                    )}
                    class="settings-input w-72 max-w-full"
                    value={joinInvite()}
                    onInput={(event) =>
                      setJoinInvite(event.currentTarget.value)
                    }
                  />
                  <Button
                    type="submit"
                    variant="secondary"
                    size="sm"
                    disabled={busy() || !joinInvite().trim()}
                  >
                    {t('roxAccount.scopeJoinTeam')}
                  </Button>
                </form>
              </SettingsRow>
            </SettingsCard>
          </SettingsSection>
        }
      >
        <Show when={query.loading()}>
          <div role="status" class="text-sm text-ink-muted">
            {t('roxAccount.statusLoading')}
          </div>
        </Show>

        <Show when={query.data()}>
          {(workspace) => {
            const inviteUrl = () =>
              `https://rox.one/@${workspace().handle}/join/${workspace().inviteCode}`;

            return (
              <>
                <SettingsSection title={workspace().teamName}>
                  <SettingsCard>
                    <SettingsRow label={t('roxAccount.teamWorkspaceRoleLabel')}>
                      <span class="rounded bg-edge-muted px-2 py-0.5 text-xs font-medium uppercase text-ink-muted">
                        {workspace().viewerRole}
                      </span>
                    </SettingsRow>
                    <SettingsRow
                      label={t('roxAccount.teamWorkspaceHandleLabel')}
                    >
                      <span class="font-mono text-sm text-ink">
                        @{workspace().handle}
                      </span>
                    </SettingsRow>
                    <SettingsRow
                      label={t('roxAccount.teamWorkspaceVisibilityLabel')}
                    >
                      <span class="text-sm text-ink-muted">
                        {workspace().visibility === 'public'
                          ? t('roxAccount.overviewProfilePublic')
                          : t('roxAccount.overviewProfilePrivate')}
                      </span>
                    </SettingsRow>
                    <SettingsRow label={t('roxAccount.profileChannelsSection')}>
                      <Show
                        when={workspace().publishedChannels.length > 0}
                        fallback={
                          <span class="text-xs text-ink-muted">
                            {t('roxAccount.profileNoPublishedChannels')}
                          </span>
                        }
                      >
                        <div class="flex flex-wrap justify-end gap-1.5">
                          <For each={workspace().publishedChannels}>
                            {(channel) => (
                              <span class="rounded bg-edge-muted px-2 py-0.5 text-xs text-ink">
                                #{channel.slug}
                              </span>
                            )}
                          </For>
                        </div>
                      </Show>
                    </SettingsRow>
                  </SettingsCard>
                </SettingsSection>

                <SettingsSection
                  title={t('roxAccount.teamWorkspaceInviteSection')}
                >
                  <SettingsCard>
                    <SettingsRow
                      stackOnNarrow
                      label={t('roxAccount.teamWorkspaceInviteLinkLabel')}
                      description={inviteUrl()}
                    >
                      <Button
                        variant="secondary"
                        size="sm"
                        onClick={() => {
                          fireAndForget(
                            Promise.resolve(
                              navigator.clipboard?.writeText(inviteUrl())
                            ),
                            'rox-copy-team-invite'
                          );
                          setCopiedInvite(true);
                        }}
                      >
                        {copiedInvite()
                          ? t('roxAccount.copied')
                          : t('roxAccount.copy')}
                      </Button>
                    </SettingsRow>
                    <SettingsRow
                      label={t('roxAccount.teamWorkspaceApplicationsLabel')}
                    />
                    <For
                      each={workspace().applications}
                      fallback={
                        <SettingsRow
                          label={t('roxAccount.teamWorkspaceNoApplications')}
                          muted
                        />
                      }
                    >
                      {(app) => (
                        <SettingsRow
                          stackOnNarrow
                          label={`${app.displayName} (@${app.handle})`}
                          description={app.note ?? app.requestedAt}
                        >
                          <div class="flex items-center gap-2">
                            <Button
                              variant="primary"
                              size="sm"
                              disabled={busy()}
                              onClick={() =>
                                fireAndForget(
                                  handleApplication(app.id, 'approve'),
                                  'rox-approve-join'
                                )
                              }
                            >
                              {t('roxAccount.teamWorkspaceApprove')}
                            </Button>
                            <Button
                              variant="ghost"
                              size="sm"
                              disabled={busy()}
                              onClick={() =>
                                fireAndForget(
                                  handleApplication(app.id, 'reject'),
                                  'rox-reject-join'
                                )
                              }
                            >
                              {t('roxAccount.teamWorkspaceReject')}
                            </Button>
                          </div>
                        </SettingsRow>
                      )}
                    </For>
                  </SettingsCard>
                </SettingsSection>

                <SettingsSection
                  title={t('roxAccount.teamWorkspaceDriveSection')}
                  description={t('roxAccount.teamWorkspacePrivacyGuarantee')}
                >
                  <SettingsCard>
                    <Show when={workspace().sharedDrive.deficitBytes > 0}>
                      <div
                        role="alert"
                        data-team-drive-deficit
                        class="border-b border-edge-muted bg-alert-bg px-4 py-3 text-xs font-medium text-alert-ink"
                      >
                        {t('roxAccount.teamWorkspaceDeficitBanner', {
                          deficit: formatBytes(
                            workspace().sharedDrive.deficitBytes,
                            formatLocale()
                          ),
                        })}
                      </div>
                    </Show>
                    <SettingsRow label={t('roxAccount.teamWorkspaceDriveBase')}>
                      <span class="text-sm text-ink">
                        {formatBytes(
                          workspace().sharedDrive.baseQuotaBytes,
                          formatLocale()
                        )}
                      </span>
                    </SettingsRow>
                    <SettingsRow
                      label={t('roxAccount.teamWorkspaceDriveContributions')}
                    >
                      <span class="text-sm font-medium text-ink">
                        {formatBytes(
                          workspace().sharedDrive.totalMemberContributionBytes,
                          formatLocale()
                        )}
                      </span>
                    </SettingsRow>
                    <SettingsRow label={t('roxAccount.teamWorkspaceDriveUsed')}>
                      <span class="text-sm text-ink">
                        {formatBytes(
                          workspace().sharedDrive.usedBytes,
                          formatLocale()
                        )}
                      </span>
                    </SettingsRow>
                    <SettingsRow label={t('roxAccount.teamWorkspaceDriveFree')}>
                      <span class="text-sm font-medium text-ink">
                        {formatBytes(
                          workspace().sharedDrive.freeBytes,
                          formatLocale()
                        )}
                      </span>
                    </SettingsRow>
                  </SettingsCard>
                </SettingsSection>
              </>
            );
          }}
        </Show>
      </Show>
    </SettingsPage>
  );
}
