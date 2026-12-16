import { useCalendarView } from '@app/features/calendar/components/CalendarViewContext';
import { DEFAULT_CALENDAR_SOURCE } from '@app/features/calendar/types';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import ArrowSquareOutIcon from '@icon/system/regular/arrow-square-out.svg';
import ArrowsClockwiseIcon from '@icon/system/regular/arrows-clockwise.svg';
import CopyIcon from '@icon/system/regular/copy.svg';
import GlobeIcon from '@icon/system/regular/globe.svg';
import LinkIcon from '@icon/system/regular/link.svg';
import TrashIcon from '@icon/system/regular/trash.svg';
import UsersIcon from '@icon/system/regular/users.svg';
import XIcon from '@icon/system/regular/x.svg';
import type {
  CalendarShare,
  CalendarShareRole,
} from '@service-email/calendar-sharing';
import { Button, cn, Dialog, Panel, ToggleSwitch } from '@ui';
import { createEffect, createMemo, createSignal, For, Show } from 'solid-js';
import {
  useCalendarShareSettingsQuery,
  useCreateCalendarShareMutation,
  useRevokeCalendarShareMutation,
  useRevokePublicCalendarLinkMutation,
  useUpdateCalendarShareRoleMutation,
  useUpsertPublicCalendarLinkMutation,
} from './queries';

type ShareTab = 'people' | 'public';

export function buildPublicCalendarUrl(token: string, origin?: string): string {
  const base =
    origin ??
    (typeof window !== 'undefined'
      ? window.location.origin
      : 'https://app.rox.one');
  return `${base}/app/shared-calendar/${encodeURIComponent(token)}`;
}

export function buildShareInviteUrl(token: string, origin?: string): string {
  const base =
    origin ??
    (typeof window !== 'undefined'
      ? window.location.origin
      : 'https://app.rox.one');
  return `${base}/app/calendar/share/${encodeURIComponent(token)}`;
}

export function buildBookingProfileUrl(
  profileId: string,
  origin?: string
): string {
  const base =
    origin ??
    (typeof window !== 'undefined'
      ? window.location.origin
      : 'https://app.rox.one');
  return `${base}/app/book/${encodeURIComponent(profileId)}`;
}

async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}

export function roleLabel(role: CalendarShareRole): string {
  switch (role) {
    case 'free_busy':
      return t('calendar.shareRoleFreeBusy');
    case 'view':
      return t('calendar.shareRoleView');
    case 'edit':
      return t('calendar.shareRoleEdit');
  }
}

export function ShareCalendarDialog(props: {
  open: boolean;
  onClose: () => void;
  initialCalendarId?: string;
}) {
  const calendarView = useCalendarView();
  const ownedCalendars = createMemo(() =>
    calendarView
      .sources()
      .filter(
        (source) =>
          source.id !== DEFAULT_CALENDAR_SOURCE.id && !source.isSubscription
      )
  );

  const [selectedCalendarId, setSelectedCalendarId] = createSignal<string>();
  const [activeTab, setActiveTab] = createSignal<ShareTab>('people');
  const [recipientEmail, setRecipientEmail] = createSignal('');
  const [inviteRole, setInviteRole] = createSignal<CalendarShareRole>('view');

  createEffect(() => {
    if (!props.open) return;
    const calendars = ownedCalendars();
    const current = selectedCalendarId();
    if (
      props.initialCalendarId &&
      calendars.some((c) => c.id === props.initialCalendarId)
    ) {
      setSelectedCalendarId(props.initialCalendarId);
      return;
    }
    if (current && calendars.some((c) => c.id === current)) return;
    const primary = calendars.find((c) => c.isPrimary) ?? calendars[0];
    setSelectedCalendarId(primary?.id);
  });

  const settingsQuery = useCalendarShareSettingsQuery(selectedCalendarId);
  const createShare = useCreateCalendarShareMutation(selectedCalendarId);
  const updateRole = useUpdateCalendarShareRoleMutation(selectedCalendarId);
  const revokeShare = useRevokeCalendarShareMutation(selectedCalendarId);
  const upsertPublicLink =
    useUpsertPublicCalendarLinkMutation(selectedCalendarId);
  const revokePublicLink =
    useRevokePublicCalendarLinkMutation(selectedCalendarId);

  const publicLink = () => settingsQuery.data?.publicLink ?? null;
  const bookingProfileId = () =>
    settingsQuery.data?.bookingProfileId ??
    publicLink()?.bookingProfileId ??
    null;

  const publicUrl = () =>
    publicLink()?.enabled && publicLink()?.token
      ? buildPublicCalendarUrl(publicLink()?.token ?? '')
      : '';

  const handleInviteSubmit = (event: SubmitEvent) => {
    event.preventDefault();
    const email = recipientEmail().trim();
    if (!email || createShare.isPending) return;
    createShare.mutate(
      { recipientEmail: email, role: inviteRole() },
      {
        onSuccess: () => {
          setRecipientEmail('');
          toast.success(t('calendar.shareInviteSent'));
        },
        onError: (err) => {
          toast.failure(
            err instanceof Error && err.message
              ? err.message
              : t('calendar.shareActionFailed')
          );
        },
      }
    );
  };

  const handleRoleChange = (share: CalendarShare, role: CalendarShareRole) => {
    updateRole.mutate(
      { shareId: share.id, role },
      {
        onSuccess: () => toast.success(t('calendar.shareRoleUpdated')),
        onError: () => toast.failure(t('calendar.shareActionFailed')),
      }
    );
  };

  const handleRevoke = (share: CalendarShare) => {
    revokeShare.mutate(share.id, {
      onSuccess: () => toast.success(t('calendar.shareRevoked')),
      onError: () => toast.failure(t('calendar.shareActionFailed')),
    });
  };

  const handleTogglePublicEnabled = (enabled: boolean) => {
    const showEventTitles = publicLink()?.showEventTitles ?? false;
    upsertPublicLink.mutate(
      { enabled, showEventTitles, regenerateToken: false },
      {
        onSuccess: () =>
          toast.success(
            enabled
              ? t('calendar.sharePublicEnabledToast')
              : t('calendar.sharePublicDisabledToast')
          ),
        onError: () => toast.failure(t('calendar.shareActionFailed')),
      }
    );
  };

  const handleToggleShowTitles = (showEventTitles: boolean) => {
    upsertPublicLink.mutate(
      { enabled: true, showEventTitles, regenerateToken: false },
      {
        onSuccess: () => toast.success(t('calendar.sharePublicUpdatedToast')),
        onError: () => toast.failure(t('calendar.shareActionFailed')),
      }
    );
  };

  const handleRegeneratePublicLink = () => {
    const showEventTitles = publicLink()?.showEventTitles ?? false;
    upsertPublicLink.mutate(
      { enabled: true, showEventTitles, regenerateToken: true },
      {
        onSuccess: () => toast.success(t('calendar.sharePublicRotatedToast')),
        onError: () => toast.failure(t('calendar.shareActionFailed')),
      }
    );
  };

  const handleRevokePublicLink = () => {
    revokePublicLink.mutate(undefined, {
      onSuccess: () => toast.success(t('calendar.sharePublicRevokedToast')),
      onError: () => toast.failure(t('calendar.shareActionFailed')),
    });
  };

  const handleCopy = async (text: string) => {
    if (await copyText(text)) {
      toast.success(t('calendar.shareLinkCopied'));
    } else {
      toast.failure(t('calendar.shareCopyFailed'));
    }
  };

  return (
    <Dialog
      open={props.open}
      onOpenChange={(open) => {
        if (!open) props.onClose();
      }}
      position="center"
      class="w-full max-w-xl"
    >
      <Panel depth={2} class="rounded-xl overflow-hidden">
        <Panel.Header class="flex items-center justify-between gap-3 px-6 py-4 border-b border-edge">
          <div class="min-w-0">
            <Dialog.Title class="text-base font-semibold text-ink">
              {t('calendar.shareDialogTitle')}
            </Dialog.Title>
            <Dialog.Description class="text-xs text-ink-muted mt-0.5">
              {t('calendar.shareDialogDescription')}
            </Dialog.Description>
          </div>
          <Button
            type="button"
            variant="ghost"
            size="icon-sm"
            aria-label={t('common.close')}
            onClick={props.onClose}
          >
            <XIcon class="size-4" />
          </Button>
        </Panel.Header>

        <Panel.Body class="p-6 flex flex-col gap-5">
          <Show when={ownedCalendars().length > 1}>
            <label class="flex flex-col gap-1.5 text-xs font-medium text-ink-muted">
              <span>{t('calendar.shareCalendarSelect')}</span>
              <select
                value={selectedCalendarId() ?? ''}
                onChange={(e) => setSelectedCalendarId(e.currentTarget.value)}
                class="h-9 rounded-lg border border-edge bg-surface px-3 text-sm text-ink focus:outline-none focus:ring-2 focus:ring-accent"
              >
                <For each={ownedCalendars()}>
                  {(cal) => (
                    <option value={cal.id}>
                      {cal.name}
                      {cal.emailAddress ? ` (${cal.emailAddress})` : ''}
                    </option>
                  )}
                </For>
              </select>
            </label>
          </Show>

          <div
            role="tablist"
            class="grid grid-cols-2 gap-1 rounded-lg bg-surface-muted p-1"
          >
            <button
              type="button"
              role="tab"
              aria-selected={activeTab() === 'people'}
              class={cn(
                'flex items-center justify-center gap-2 rounded-md px-3 py-1.5 text-sm font-medium transition-colors',
                activeTab() === 'people'
                  ? 'bg-surface text-ink shadow-xs'
                  : 'text-ink-muted hover:text-ink'
              )}
              onClick={() => setActiveTab('people')}
            >
              <UsersIcon class="size-4" />
              <span>{t('calendar.shareTabPeople')}</span>
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={activeTab() === 'public'}
              class={cn(
                'flex items-center justify-center gap-2 rounded-md px-3 py-1.5 text-sm font-medium transition-colors',
                activeTab() === 'public'
                  ? 'bg-surface text-ink shadow-xs'
                  : 'text-ink-muted hover:text-ink'
              )}
              onClick={() => setActiveTab('public')}
            >
              <GlobeIcon class="size-4" />
              <span>{t('calendar.shareTabPublic')}</span>
            </button>
          </div>

          <Show when={activeTab() === 'people'}>
            <form
              onSubmit={handleInviteSubmit}
              class="flex flex-col sm:flex-row gap-2"
            >
              <input
                type="email"
                required
                value={recipientEmail()}
                onInput={(e) => setRecipientEmail(e.currentTarget.value)}
                placeholder={t('calendar.shareEmailPlaceholder')}
                aria-label={t('calendar.shareEmailPlaceholder')}
                class="h-9 flex-1 rounded-lg border border-edge bg-surface px-3 text-sm text-ink placeholder:text-ink-muted focus:outline-none focus:ring-2 focus:ring-accent"
              />
              <select
                value={inviteRole()}
                onChange={(e) =>
                  setInviteRole(e.currentTarget.value as CalendarShareRole)
                }
                aria-label={t('calendar.shareRoleLabel')}
                class="h-9 rounded-lg border border-edge bg-surface px-2.5 text-sm text-ink focus:outline-none focus:ring-2 focus:ring-accent"
              >
                <option value="free_busy">
                  {t('calendar.shareRoleFreeBusy')}
                </option>
                <option value="view">{t('calendar.shareRoleView')}</option>
                <option value="edit">{t('calendar.shareRoleEdit')}</option>
              </select>
              <Button
                type="submit"
                variant="primary"
                size="md"
                disabled={createShare.isPending || !selectedCalendarId()}
              >
                {t('calendar.shareInviteButton')}
              </Button>
            </form>

            <div class="flex flex-col gap-2">
              <Show
                when={(settingsQuery.data?.shares.length ?? 0) > 0}
                fallback={
                  <p class="rounded-lg border border-dashed border-edge px-4 py-5 text-center text-sm text-ink-muted">
                    {t('calendar.sharePeopleEmpty')}
                  </p>
                }
              >
                <For each={settingsQuery.data?.shares ?? []}>
                  {(share) => (
                    <div class="flex items-center justify-between gap-2 rounded-lg border border-edge bg-surface px-3 py-2.5">
                      <div class="min-w-0 flex-1">
                        <div class="flex items-center gap-2">
                          <span class="truncate text-sm font-medium text-ink">
                            {share.recipientEmail}
                          </span>
                          <span
                            class={cn(
                              'shrink-0 rounded-full px-2 py-0.5 text-xxs font-medium',
                              share.status === 'accepted'
                                ? 'bg-success/15 text-success'
                                : 'bg-warning/15 text-warning'
                            )}
                          >
                            {share.status === 'accepted'
                              ? t('calendar.shareStatusAccepted')
                              : t('calendar.shareStatusPending')}
                          </span>
                        </div>
                      </div>
                      <div class="flex items-center gap-1.5 shrink-0">
                        <select
                          value={share.role}
                          disabled={updateRole.isPending}
                          aria-label={t('calendar.shareRoleLabel')}
                          onChange={(e) =>
                            handleRoleChange(
                              share,
                              e.currentTarget.value as CalendarShareRole
                            )
                          }
                          class="h-8 rounded-md border border-edge bg-surface px-2 text-xs text-ink"
                        >
                          <option value="free_busy">
                            {t('calendar.shareRoleFreeBusy')}
                          </option>
                          <option value="view">
                            {t('calendar.shareRoleView')}
                          </option>
                          <option value="edit">
                            {t('calendar.shareRoleEdit')}
                          </option>
                        </select>
                        <Button
                          type="button"
                          variant="ghost"
                          size="icon-sm"
                          aria-label={t('calendar.shareCopyInviteLink')}
                          tooltip={{
                            content: t('calendar.shareCopyInviteLink'),
                          }}
                          onClick={() =>
                            fireAndForget(
                              handleCopy(
                                buildShareInviteUrl(share.inviteToken)
                              ),
                              'calendar-share'
                            )
                          }
                        >
                          <LinkIcon class="size-3.5" />
                        </Button>
                        <Button
                          type="button"
                          variant="ghost"
                          size="icon-sm"
                          aria-label={t('calendar.shareRevokeAccess')}
                          tooltip={{ content: t('calendar.shareRevokeAccess') }}
                          disabled={revokeShare.isPending}
                          onClick={() => handleRevoke(share)}
                        >
                          <TrashIcon class="size-3.5 text-failure" />
                        </Button>
                      </div>
                    </div>
                  )}
                </For>
              </Show>
            </div>
          </Show>

          <Show when={activeTab() === 'public'}>
            <div class="flex flex-col gap-4">
              <div class="flex items-center justify-between gap-4 rounded-lg border border-edge bg-surface p-4">
                <div class="min-w-0">
                  <div class="text-sm font-medium text-ink">
                    {t('calendar.sharePublicToggleTitle')}
                  </div>
                  <p class="text-xs text-ink-muted mt-0.5">
                    {t('calendar.sharePublicToggleDescription')}
                  </p>
                </div>
                <ToggleSwitch
                  size="md"
                  checked={Boolean(publicLink()?.enabled)}
                  disabled={upsertPublicLink.isPending || !selectedCalendarId()}
                  aria-label={t('calendar.sharePublicToggleTitle')}
                  onChange={handleTogglePublicEnabled}
                />
              </div>

              <Show when={publicLink()?.enabled}>
                <div class="flex flex-col gap-3 rounded-lg border border-edge bg-surface p-4">
                  <div class="flex items-center gap-2">
                    <input
                      type="text"
                      readOnly
                      value={publicUrl()}
                      aria-label={t('calendar.sharePublicUrlLabel')}
                      class="h-9 flex-1 rounded-lg border border-edge bg-surface-muted px-3 text-xs font-mono text-ink"
                    />
                    <Button
                      type="button"
                      variant="secondary"
                      size="sm"
                      onClick={() =>
                        fireAndForget(handleCopy(publicUrl()), 'calendar-share')
                      }
                    >
                      <CopyIcon class="size-3.5 mr-1.5" />
                      {t('calendar.shareCopyButton')}
                    </Button>
                    <a
                      href={publicUrl()}
                      target="_blank"
                      rel="noopener noreferrer"
                      class="inline-flex h-8 items-center justify-center rounded-lg border border-edge px-2.5 text-xs font-medium text-ink hover:bg-hover"
                      aria-label={t('calendar.shareOpenPublicLink')}
                    >
                      <ArrowSquareOutIcon class="size-3.5" />
                    </a>
                  </div>

                  <div class="flex items-center justify-between gap-4 pt-2 border-t border-edge">
                    <div class="min-w-0">
                      <div class="text-sm font-medium text-ink">
                        {t('calendar.sharePublicShowTitles')}
                      </div>
                      <p class="text-xs text-ink-muted mt-0.5">
                        {t('calendar.sharePublicShowTitlesHint')}
                      </p>
                    </div>
                    <ToggleSwitch
                      size="md"
                      checked={Boolean(publicLink()?.showEventTitles)}
                      disabled={upsertPublicLink.isPending}
                      aria-label={t('calendar.sharePublicShowTitles')}
                      onChange={handleToggleShowTitles}
                    />
                  </div>

                  <div class="flex items-center justify-between gap-2 pt-2 border-t border-edge">
                    <Button
                      type="button"
                      variant="ghost"
                      size="sm"
                      disabled={upsertPublicLink.isPending}
                      onClick={handleRegeneratePublicLink}
                    >
                      <ArrowsClockwiseIcon class="size-3.5 mr-1.5" />
                      {t('calendar.sharePublicRotateButton')}
                    </Button>
                    <Button
                      type="button"
                      variant="ghost"
                      size="sm"
                      class="text-failure hover:text-failure"
                      disabled={revokePublicLink.isPending}
                      onClick={handleRevokePublicLink}
                    >
                      <TrashIcon class="size-3.5 mr-1.5" />
                      {t('calendar.sharePublicRevokeButton')}
                    </Button>
                  </div>
                </div>
              </Show>

              <div class="rounded-lg border border-edge bg-surface-muted/60 p-4 flex flex-col gap-2">
                <div class="text-xs font-semibold text-ink">
                  {t('calendar.shareBookingDistinctionTitle')}
                </div>
                <p class="text-xs text-ink-muted">
                  {t('calendar.shareBookingDistinctionHint')}
                </p>
                <div class="flex items-center gap-2 pt-1">
                  <Show
                    when={bookingProfileId()}
                    fallback={
                      <a
                        href="/app/scheduling"
                        class="inline-flex items-center gap-1.5 text-xs font-medium text-accent hover:underline"
                      >
                        <LinkIcon class="size-3.5" />
                        <span>{t('calendar.shareOpenBookingSettings')}</span>
                      </a>
                    }
                  >
                    {(profileId) => (
                      <>
                        <Button
                          type="button"
                          variant="secondary"
                          size="sm"
                          onClick={() =>
                            fireAndForget(
                              handleCopy(buildBookingProfileUrl(profileId())),
                              'calendar-share'
                            )
                          }
                        >
                          <CopyIcon class="size-3.5 mr-1.5" />
                          {t('calendar.shareCopyBookingLink')}
                        </Button>
                        <a
                          href={buildBookingProfileUrl(profileId())}
                          target="_blank"
                          rel="noopener noreferrer"
                          class="inline-flex items-center gap-1 text-xs font-medium text-accent hover:underline"
                        >
                          <span>{t('calendar.shareOpenBookingPage')}</span>
                          <ArrowSquareOutIcon class="size-3.5" />
                        </a>
                      </>
                    )}
                  </Show>
                </div>
              </div>
            </div>
          </Show>
        </Panel.Body>
      </Panel>
    </Dialog>
  );
}
