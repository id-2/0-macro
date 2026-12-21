import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button, ToggleSwitch } from '@ui';
import { createEffect, createSignal, For, Show } from 'solid-js';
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
import type { DmPolicy, ProfilePrivacySnapshot } from './types';
import { isSafeProfileUrl } from './types';

export function ProfilePrivacy() {
  const scope = useAccountScope();
  const query = useScopedQuery<ProfilePrivacySnapshot>(
    () => 'profile-privacy',
    (ctx) => scope.client().fetchProfilePrivacy(ctx)
  );

  const [displayNameDraft, setDisplayNameDraft] = useScopedDraft(() => '');
  const [bioDraft, setBioDraft] = useScopedDraft(() => '');
  const [newLinkDraft, setNewLinkDraft] = useScopedDraft(() => '');
  const [linksDraft, setLinksDraft] = useScopedDraft<string[]>(() => []);
  const [visibilityDraft, setVisibilityDraft] = useScopedDraft<
    'private' | 'public'
  >(() => 'private');
  const [showRoxEmailDraft, setShowRoxEmailDraft] = useScopedDraft(() => false);
  const [allowIndexingDraft, setAllowIndexingDraft] = useScopedDraft(
    () => false
  );
  const [dmPolicyDraft, setDmPolicyDraft] = useScopedDraft<DmPolicy>(
    () => 'requests'
  );
  const [linkError, setLinkError] = useScopedDraft<string | undefined>(
    () => undefined
  );
  const [hideWarningVisible, setHideWarningVisible] = useScopedDraft(
    () => false
  );
  const [copiedKey, setCopiedKey] = createSignal<'short' | 'full' | null>(null);
  const [saving, setSaving] = createSignal(false);
  const [savedBanner, setSavedBanner] = useScopedDraft(() => false);

  createEffect(() => {
    const loaded = query.data();
    if (!loaded) return;
    setDisplayNameDraft(loaded.displayName);
    setBioDraft(loaded.bio);
    setLinksDraft([...loaded.links]);
    setVisibilityDraft(loaded.visibility);
    setShowRoxEmailDraft(loaded.showRoxEmail);
    setAllowIndexingDraft(loaded.allowIndexing);
    setDmPolicyDraft(loaded.dmPolicy);
  });

  const handleAddLink = () => {
    const trimmed = newLinkDraft().trim();
    if (!trimmed) return;
    if (!isSafeProfileUrl(trimmed)) {
      setLinkError(t('roxAccount.profileLinkInvalid'));
      return;
    }
    setLinkError(undefined);
    if (!linksDraft().includes(trimmed)) {
      setLinksDraft([...linksDraft(), trimmed]);
    }
    setNewLinkDraft('');
  };

  const handleToggleVisibility = (nextPublic: boolean) => {
    const next = nextPublic ? 'public' : 'private';
    if (visibilityDraft() === 'public' && next === 'private') {
      setHideWarningVisible(true);
    }
    setVisibilityDraft(next);
  };

  const handleSave = async () => {
    if (saving()) return;
    setSaving(true);
    setSavedBanner(false);
    const req = scope.beginScopedRequest();
    try {
      const updated = await scope.client().updateProfilePrivacy(req.context, {
        displayName: displayNameDraft().trim(),
        bio: bioDraft(),
        links: linksDraft(),
        visibility: visibilityDraft(),
        showRoxEmail: showRoxEmailDraft(),
        allowIndexing: allowIndexingDraft(),
        dmPolicy: dmPolicyDraft(),
      });
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        query.mutateLocal(updated);
        setSavedBanner(true);
      }
    } finally {
      req.finish();
      setSaving(false);
    }
  };

  const copyLink = async (kind: 'short' | 'full', value: string) => {
    try {
      await navigator.clipboard?.writeText(value);
    } catch {
      // Clipboard may be unavailable in non-secure test contexts.
    }
    setCopiedKey(kind);
  };

  return (
    <SettingsPage
      title={t('roxAccount.profileTitle')}
      description={t('roxAccount.profileDescription')}
      signpost={<ScopeOwnershipNotice />}
      actions={
        <Button
          variant="primary"
          size="sm"
          disabled={saving() || query.loading()}
          onClick={() => fireAndForget(handleSave(), 'rox-profile-save')}
        >
          {t('roxAccount.save')}
        </Button>
      }
    >
      <Show when={query.loading()}>
        <div role="status" class="text-sm text-ink-muted">
          {t('roxAccount.statusLoading')}
        </div>
      </Show>

      <Show when={savedBanner()}>
        <div
          role="status"
          class="rounded-lg border border-edge-muted bg-accent-bg px-3 py-2 text-xs font-medium text-accent"
        >
          {t('roxAccount.profileSaved')}
        </div>
      </Show>

      <Show when={query.data()}>
        {(data) => {
          const shortLink = () => `https://rox.one/${data().handle}`;
          const fullLink = () => `https://rox.one/@${data().handle}`;

          return (
            <>
              <SettingsSection title={t('roxAccount.profileIdentitySection')}>
                <SettingsCard>
                  <SettingsRow
                    stackOnNarrow
                    label={t('roxAccount.profileDisplayNameLabel')}
                  >
                    <input
                      type="text"
                      aria-label={t('roxAccount.profileDisplayNameLabel')}
                      class="settings-input w-72 max-w-full"
                      value={displayNameDraft()}
                      onInput={(event) =>
                        setDisplayNameDraft(event.currentTarget.value)
                      }
                    />
                  </SettingsRow>
                  <SettingsRow
                    stackOnNarrow
                    align="start"
                    label={t('roxAccount.profileBioLabel')}
                  >
                    <textarea
                      aria-label={t('roxAccount.profileBioLabel')}
                      placeholder={t('roxAccount.profileBioPlaceholder')}
                      rows={3}
                      class="settings-input min-h-20 w-72 max-w-full resize-y py-2"
                      value={bioDraft()}
                      onInput={(event) =>
                        setBioDraft(event.currentTarget.value)
                      }
                    />
                  </SettingsRow>
                  <SettingsRow
                    stackOnNarrow
                    align="start"
                    label={t('roxAccount.profileLinksLabel')}
                    description={t('roxAccount.profileLinksHint')}
                  >
                    <div class="flex w-72 max-w-full flex-col gap-2">
                      <div class="flex items-center gap-2">
                        <input
                          type="url"
                          aria-label={t('roxAccount.profileLinksLabel')}
                          placeholder="https://example.com"
                          class="settings-input min-w-0 flex-1"
                          value={newLinkDraft()}
                          onInput={(event) => {
                            setNewLinkDraft(event.currentTarget.value);
                            setLinkError(undefined);
                          }}
                        />
                        <Button
                          variant="secondary"
                          size="sm"
                          onClick={handleAddLink}
                        >
                          {t('roxAccount.profileAddLink')}
                        </Button>
                      </div>
                      <Show when={linkError()}>
                        {(err) => (
                          <span role="alert" class="text-xs text-failure">
                            {err()}
                          </span>
                        )}
                      </Show>
                      <For each={linksDraft()}>
                        {(link) => (
                          <div class="flex items-center justify-between gap-2 rounded-md border border-edge-muted px-2.5 py-1.5 text-xs">
                            <span class="truncate text-ink">{link}</span>
                            <Button
                              variant="ghost"
                              size="sm"
                              onClick={() =>
                                setLinksDraft(
                                  linksDraft().filter((item) => item !== link)
                                )
                              }
                            >
                              {t('roxAccount.remove')}
                            </Button>
                          </div>
                        )}
                      </For>
                    </div>
                  </SettingsRow>
                </SettingsCard>
              </SettingsSection>

              <SettingsSection title={t('roxAccount.profilePrivacySection')}>
                <SettingsCard>
                  <SettingsRow
                    stackOnNarrow
                    label={t('roxAccount.profileVisibilityLabel')}
                    description={t('roxAccount.profileVisibilityDesc')}
                  >
                    <ToggleSwitch
                      size="md"
                      label={t('roxAccount.profileVisibilityLabel')}
                      labelClass="sr-only"
                      checked={visibilityDraft() === 'public'}
                      onChange={handleToggleVisibility}
                    />
                  </SettingsRow>
                  <Show
                    when={
                      hideWarningVisible() || visibilityDraft() === 'private'
                    }
                  >
                    <div
                      role="note"
                      class="border-t border-edge-muted bg-alert-bg px-4 py-2.5 text-xs text-alert-ink"
                    >
                      {t('roxAccount.profileHideWarning')}
                    </div>
                  </Show>
                  <SettingsRow
                    stackOnNarrow
                    label={t('roxAccount.profileShowRoxEmailLabel')}
                    description={t('roxAccount.profileShowRoxEmailNotice')}
                  >
                    <ToggleSwitch
                      size="md"
                      label={t('roxAccount.profileShowRoxEmailLabel')}
                      labelClass="sr-only"
                      checked={showRoxEmailDraft()}
                      onChange={setShowRoxEmailDraft}
                    />
                  </SettingsRow>
                  <SettingsRow
                    stackOnNarrow
                    label={t('roxAccount.profileAllowIndexingLabel')}
                    description={t('roxAccount.profileAllowIndexingDesc')}
                  >
                    <ToggleSwitch
                      size="md"
                      label={t('roxAccount.profileAllowIndexingLabel')}
                      labelClass="sr-only"
                      checked={allowIndexingDraft()}
                      onChange={setAllowIndexingDraft}
                    />
                  </SettingsRow>
                </SettingsCard>
              </SettingsSection>

              <SettingsSection title={t('roxAccount.profileDmSection')}>
                <SettingsCard>
                  <SettingsRow
                    stackOnNarrow
                    label={t('roxAccount.profileDmPolicyLabel')}
                  >
                    <select
                      aria-label={t('roxAccount.profileDmPolicyLabel')}
                      class="settings-input w-56 max-w-full"
                      value={dmPolicyDraft()}
                      onChange={(event) =>
                        setDmPolicyDraft(event.currentTarget.value as DmPolicy)
                      }
                    >
                      <option value="everyone">
                        {t('roxAccount.profileDmEveryone')}
                      </option>
                      <option value="requests">
                        {t('roxAccount.profileDmRequests')}
                      </option>
                      <option value="friends">
                        {t('roxAccount.profileDmFriends')}
                      </option>
                      <option value="nobody">
                        {t('roxAccount.profileDmNobody')}
                      </option>
                    </select>
                  </SettingsRow>
                </SettingsCard>
              </SettingsSection>

              <SettingsSection title={t('roxAccount.profileChannelsSection')}>
                <SettingsCard>
                  <For
                    each={data().publishedChannels}
                    fallback={
                      <SettingsRow
                        label={t('roxAccount.profileNoPublishedChannels')}
                        muted
                      />
                    }
                  >
                    {(channel) => (
                      <SettingsRow
                        label={channel.name}
                        description={`/${channel.slug}`}
                      >
                        <span class="rounded bg-edge-muted px-2 py-0.5 text-xs text-ink-muted">
                          {channel.published
                            ? t('roxAccount.overviewProfilePublic')
                            : t('roxAccount.overviewProfilePrivate')}
                        </span>
                      </SettingsRow>
                    )}
                  </For>
                </SettingsCard>
              </SettingsSection>

              <SettingsSection title={t('roxAccount.profileShareSection')}>
                <SettingsCard>
                  <SettingsRow
                    stackOnNarrow
                    label={t('roxAccount.profileShortLinkLabel')}
                    description={shortLink()}
                  >
                    <Button
                      variant="secondary"
                      size="sm"
                      onClick={() =>
                        fireAndForget(
                          copyLink('short', shortLink()),
                          'rox-copy-link'
                        )
                      }
                    >
                      {copiedKey() === 'short'
                        ? t('roxAccount.copied')
                        : t('roxAccount.copy')}
                    </Button>
                  </SettingsRow>
                  <SettingsRow
                    stackOnNarrow
                    label={t('roxAccount.profileFullLinkLabel')}
                    description={fullLink()}
                  >
                    <Button
                      variant="secondary"
                      size="sm"
                      onClick={() =>
                        fireAndForget(
                          copyLink('full', fullLink()),
                          'rox-copy-link'
                        )
                      }
                    >
                      {copiedKey() === 'full'
                        ? t('roxAccount.copied')
                        : t('roxAccount.copy')}
                    </Button>
                  </SettingsRow>
                </SettingsCard>
              </SettingsSection>
            </>
          );
        }}
      </Show>
    </SettingsPage>
  );
}
