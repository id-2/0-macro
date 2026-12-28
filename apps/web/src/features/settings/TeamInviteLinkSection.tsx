import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { writeClipboardData } from '@core/util/dataTransfer';
import { fireAndForget } from '@core/util/fireAndForget';
import { getWebOrigin } from '@core/util/webOrigin';
import ArrowsClockwiseIcon from '@icon/system/regular/arrows-clockwise.svg';
import GearIcon from '@icon/system/regular/gear.svg';
import LinkIcon from '@icon/system/regular/link.svg';
import PowerIcon from '@icon/system/regular/power.svg';
import {
  useCreateTeamInviteLinkMutation,
  useDeleteTeamInviteLinkMutation,
  useTeamInviteLinkQuery,
} from '@queries/team/invite-link';
import { Button, ConfirmDialog, CopyButton, Dropdown } from '@ui';
import { createSignal, Show } from 'solid-js';
import { SettingsActionSkeleton } from './components/settings-skeletons';

type InviteLinkPayload = {
  token?: string | null;
  invite_url?: string | null;
  handle?: string | null;
};

/** Canonical v2 team invite URL (`https://rox.one/@{handle}/join/{code}`). */
export function teamInviteLinkV2Url(handle: string, code: string) {
  const normalized = handle.trim().replace(/^@+/, '').toLowerCase();
  return `https://rox.one/@${encodeURIComponent(normalized)}/join/${encodeURIComponent(code)}`;
}

/**
 * The page a team invite link opens; prefers the v2 `https://rox.one/@handle/join/<code>`
 * URL when provided by the backend or when the team's `@handle` is known, and
 * falls back to `/app/team-invite?link={token}` for legacy links.
 */
export function teamInviteLinkUrl(
  token: string,
  options?: { handle?: string | null; inviteUrl?: string | null }
) {
  if (options?.inviteUrl) {
    return options.inviteUrl;
  }
  if (options?.handle) {
    return teamInviteLinkV2Url(options.handle, token);
  }
  return `${getWebOrigin()}/app/team-invite?link=${encodeURIComponent(token)}`;
}

/**
 * Copies the join page. The copy buttons confirm in place; a reset, whose
 * confirm dialog closes, announces the new link's copy with a toast.
 */
async function copyTeamInviteLink(
  token: string,
  options: {
    announce?: boolean;
    handle?: string | null;
    inviteUrl?: string | null;
  } = {}
) {
  const url = teamInviteLinkUrl(token, options);
  if (await writeClipboardData({ 'text/plain': url })) {
    if (options.announce) toast.success(t('settingsTeam.linkCopied'));
    return true;
  }
  toast.failure(t('settingsTeam.linkCopyFailed'));
  return false;
}

/** Creates the team's link and resolves to its token, or undefined on failure. */
async function createInviteLink(
  createLink: ReturnType<typeof useCreateTeamInviteLinkMutation>,
  teamId: string
) {
  try {
    return await createLink.mutateAsync({ teamId });
  } catch {
    // The mutation reports its own failure.
    return undefined;
  }
}

/**
 * Copies the team's invite link, creating the first one when the team has
 * none. While the link is unknown (it never loaded) the button stays disabled:
 * creating one would replace a link people already share.
 */
export function CopyTeamInviteLinkButton(props: {
  teamId: string;
  teamHandle?: string | null;
  class?: string;
}) {
  const linkQuery = useTeamInviteLinkQuery(
    () => props.teamId,
    () => true
  );
  const linkData = () =>
    linkQuery.isPending
      ? undefined
      : (linkQuery.data as InviteLinkPayload | undefined);
  const resolvedHandle = () => linkData()?.handle ?? props.teamHandle ?? null;
  const createLink = useCreateTeamInviteLinkMutation();
  const token = () =>
    linkQuery.isPending ? undefined : (linkData()?.token ?? null);
  const inviteUrl = () => linkData()?.invite_url ?? null;
  const unknown = () => !linkQuery.isPending && linkQuery.data === undefined;
  const handleCopy = async () => {
    const current = token();
    if (current) {
      return copyTeamInviteLink(current, {
        handle: resolvedHandle(),
        inviteUrl: inviteUrl(),
      });
    }
    if (inviteUrl()) {
      return copyTeamInviteLink('', { inviteUrl: inviteUrl() });
    }
    if (current !== null || unknown()) return false;
    const created = await createInviteLink(createLink, props.teamId);
    return created
      ? copyTeamInviteLink(created, { handle: resolvedHandle() })
      : false;
  };
  return (
    <CopyButton
      variant="secondary"
      class={props.class}
      disabled={linkQuery.isPending || createLink.isPending || unknown()}
      onClick={handleCopy}
      icon={<LinkIcon class="size-4" />}
    >
      {t('settingsTeam.copyInviteLink')}
    </CopyButton>
  );
}

/**
 * The team's shareable invite link: anyone who opens it can join the team.
 * Anyone who may invite can copy it or create the first one; admins can
 * reset it or turn it off from the settings menu beside it, which breaks
 * links already shared. Re-opening copies the active v2 link without rotating.
 */
export function TeamInviteLinkSection(props: {
  teamId: string;
  teamHandle?: string | null;
  canManage: boolean;
}) {
  const linkQuery = useTeamInviteLinkQuery(
    () => props.teamId,
    () => true
  );
  // Keep the cached link through a failed refetch. When it never loaded, the
  // link is unknown rather than missing: "Create link" would replace a link
  // people already share, so offer a retry instead.
  const link = () =>
    linkQuery.isPending
      ? undefined
      : (linkQuery.data as InviteLinkPayload | undefined);
  const resolvedHandle = () => link()?.handle ?? props.teamHandle ?? null;
  const inviteUrl = () => link()?.invite_url ?? null;
  const createLink = useCreateTeamInviteLinkMutation();
  const deleteLink = useDeleteTeamInviteLinkMutation();
  const [confirming, setConfirming] = createSignal<'reset' | 'off'>();

  const token = () => link()?.token ?? null;
  const activeV2Url = () => {
    const direct = inviteUrl();
    if (direct) return direct;
    const handle = resolvedHandle();
    const currentToken = token();
    if (handle && currentToken) {
      return teamInviteLinkV2Url(handle, currentToken);
    }
    return null;
  };
  const unknown = () => !linkQuery.isPending && link() === undefined;
  const busy = () =>
    linkQuery.isPending || createLink.isPending || deleteLink.isPending;

  const handleCopyOrCreate = async () => {
    const current = token();
    if (current) {
      return copyTeamInviteLink(current, {
        handle: resolvedHandle(),
        inviteUrl: inviteUrl(),
      });
    }
    if (inviteUrl()) {
      return copyTeamInviteLink('', { inviteUrl: inviteUrl() });
    }
    const created = await createInviteLink(createLink, props.teamId);
    return created
      ? copyTeamInviteLink(created, { handle: resolvedHandle() })
      : false;
  };

  const resetLink = async () => {
    const created = await createInviteLink(createLink, props.teamId);
    if (created) {
      await copyTeamInviteLink(created, {
        announce: true,
        handle: resolvedHandle(),
      });
    }
  };

  const handleConfirm = () => {
    if (confirming() === 'reset') {
      fireAndForget(resetLink(), 'team-invite-link');
    } else {
      deleteLink.mutate({ teamId: props.teamId });
    }
    setConfirming(undefined);
  };

  return (
    <>
      <div class="flex items-center justify-between gap-4">
        <div class="flex min-w-0 flex-col gap-1">
          <div class="text-sm font-medium text-ink">
            {t('settingsTeam.inviteLink')}
          </div>
          <div class="text-sm text-ink-muted">
            <Show when={!unknown()} fallback={t('settingsTeam.linkLoadFailed')}>
              {t('settingsTeam.linkDescription')}
            </Show>
          </div>
          <Show when={activeV2Url()}>
            {(url) => (
              <div class="truncate font-mono text-xs text-ink-muted">
                {url()}
              </div>
            )}
          </Show>
        </div>
        <Show
          when={!unknown()}
          fallback={
            <Button
              variant="secondary"
              class="shrink-0"
              onClick={() =>
                fireAndForget(linkQuery.refetch(), 'team-invite-link')
              }
            >
              {t('settingsTeam.retry')}
            </Button>
          }
        >
          <div class="flex shrink-0 items-center gap-1">
            <Show when={props.canManage && (token() || inviteUrl())}>
              <Dropdown>
                <Dropdown.Trigger
                  aria-label={t('settingsTeam.linkSettings')}
                  variant="ghost"
                  size="icon-md"
                  disabled={busy()}
                >
                  <GearIcon class="size-4" />
                </Dropdown.Trigger>
                <Dropdown.Content class="min-w-40">
                  <Dropdown.Group>
                    <Dropdown.Item onSelect={() => setConfirming('reset')}>
                      <ArrowsClockwiseIcon class="size-4" />
                      {t('settingsTeam.resetLink')}
                    </Dropdown.Item>
                    <Dropdown.Item
                      class="text-failure data-highlighted:text-failure data-highlighted:bg-failure-bg"
                      onSelect={() => setConfirming('off')}
                    >
                      <PowerIcon class="size-4" />
                      {t('settingsTeam.turnOff')}
                    </Dropdown.Item>
                  </Dropdown.Group>
                </Dropdown.Content>
              </Dropdown>
            </Show>
            <Show
              when={!linkQuery.isPending}
              fallback={
                <SettingsActionSkeleton label={t('settingsTeam.loadingLink')} />
              }
            >
              <CopyButton
                variant="primary"
                disabled={busy()}
                onClick={handleCopyOrCreate}
                icon={<LinkIcon class="size-4" />}
              >
                <Show
                  when={token() || inviteUrl()}
                  fallback={t('settingsTeam.createLink')}
                >
                  {t('settingsTeam.copyLink')}
                </Show>
              </CopyButton>
            </Show>
          </div>
        </Show>
      </div>
      <ConfirmDialog
        open={!!confirming()}
        onOpenChange={(open) => !open && setConfirming(undefined)}
        title={
          confirming() === 'reset'
            ? t('settingsTeam.resetTitle')
            : t('settingsTeam.turnOffTitle')
        }
        tone="danger"
        confirmLabel={
          confirming() === 'reset'
            ? t('settingsTeam.resetLink')
            : t('settingsTeam.turnOff')
        }
        onConfirm={handleConfirm}
        body={
          confirming() === 'reset'
            ? t('settingsTeam.resetText')
            : t('settingsTeam.turnOffText')
        }
      />
    </>
  );
}
