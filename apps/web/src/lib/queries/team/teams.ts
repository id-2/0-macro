import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { useIsAuthenticated, useUserId } from '@core/context/user';
import { fireAndForget } from '@core/util/fireAndForget';
import {
  catchToResult,
  ThrownResultError,
  throwOnErr,
} from '@core/util/result';
import {
  authServiceClient,
  type ToggleAutoJoinDomainErrorCode,
} from '@service-auth/client';
import type { CreateTeamRequest } from '@service-auth/generated/schemas/createTeamRequest';
import type { PatchTeamRequest } from '@service-auth/generated/schemas/patchTeamRequest';
import type { Team } from '@service-auth/generated/schemas/team';
import { TeamRole } from '@service-auth/generated/schemas/teamRole';
import type { TeamWithMembers } from '@service-auth/generated/schemas/teamWithMembers';
import type { ToggleAutoJoinDomainResponse } from '@service-auth/generated/schemas/toggleAutoJoinDomainResponse';
import type { ToggleNonAdminInvitesResponse } from '@service-auth/generated/schemas/toggleNonAdminInvitesResponse';
import {
  queryOptions,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/solid-query';
import { type Accessor, onCleanup } from 'solid-js';
import { authKeys } from '../auth';
import {
  assertQueryAccount,
  isCurrentQueryAccount,
  mutationQueryAccount,
} from '../auth/account-scope';
import {
  invalidateAiBillingSummary,
  invalidateSubscriptionStatus,
} from '../auth/ai-billing';
import { useQueryAccount } from '../auth/use-query-account';
import { invalidateUserInfo } from '../auth/user-info';
import { queryClient } from '../client';
import { queryReadyGate } from '../gate';
import { type MutationCallbacks, withCallbacks } from '../utils';
import { teamKeys } from './keys';

function fetchUserTeams() {
  return throwOnErr(() => authServiceClient.getUserTeams());
}

function fetchTeam() {
  return throwOnErr(() => authServiceClient.getTeam());
}

export const userTeamsQueryOptions = () =>
  queryOptions({
    queryKey: teamKeys.userTeams.queryKey,
    queryFn: fetchUserTeams,
  });

export function useUserTeamsQuery() {
  return useQuery(userTeamsQueryOptions);
}

export function useTeamQuery(teamId: Accessor<string>) {
  return useQuery(() => ({
    queryKey: teamKeys.detail(teamId()).queryKey,
    queryFn: fetchTeam,
    enabled: !!teamId(),
  }));
}

/** The current user's team, or `null` if they don't belong to one. */
export function useCurrentTeamQuery(enabled?: Accessor<boolean>) {
  const authenticated = useIsAuthenticated();
  return useQuery(() => ({
    queryKey: teamKeys.currentTeam.queryKey,
    queryFn: fetchTeam,
    enabled: authenticated() === true && (enabled?.() ?? true),
  }));
}

/** One view's own read of the current user's team, under a key of its own. */
export const ownCurrentTeamQueryOptions = (readId: string, enabled: boolean) =>
  queryOptions({
    queryKey: teamKeys.currentTeamRead(readId).queryKey,
    queryFn: fetchTeam,
    enabled,
    gcTime: 0,
  });

/**
 * The current user's team, read by this view alone, for a page whose answer
 * hides an action. Nothing cached and no read another view started answers
 * it: either can predate leaving the team. Offline the read pauses and
 * reports nothing; closing the view drops it, so it never goes out later.
 */
export function useOwnCurrentTeamQuery() {
  const authenticated = useIsAuthenticated();
  const client = useQueryClient();
  const readId = crypto.randomUUID();
  // Registered before the query, so it runs after the query lets go.
  onCleanup(() =>
    client.removeQueries({
      queryKey: teamKeys.currentTeamRead(readId).queryKey,
      exact: true,
    })
  );
  return useQuery(() =>
    ownCurrentTeamQueryOptions(readId, authenticated() === true)
  );
}

/**
 * Reactive boolean: true iff the current user has admin or owner team
 * role. When a team id is supplied, it must match that team. Drives
 * admin-gated UI (e.g. the companies → hidden tab and detail-page Hide button).
 */
export function useIsTeamAdmin(): (teamId?: string) => boolean {
  const userId = useUserId();
  const teamQuery = useCurrentTeamQuery();
  return (teamId) => {
    const uid = userId();
    if (!uid) return false;
    if (!queryReadyGate(teamQuery)) return false;
    const team = teamQuery.data;
    if (!team) return false;
    if (teamId !== undefined && team.team.id !== teamId) return false;
    const member = team.members.find((m) => m.user_id === uid);
    return member?.role === TeamRole.admin || member?.role === TeamRole.owner;
  };
}

/**
 * Reactive predicate: true iff the current user administers their current team
 * and `memberUserId` is a member of that team.
 */
export function useIsAdminOfTeammate(): (memberUserId: string) => boolean {
  const userId = useUserId();
  const teamQuery = useCurrentTeamQuery();
  return (memberUserId) => {
    const uid = userId();
    if (!uid || !memberUserId) return false;
    if (!queryReadyGate(teamQuery)) return false;
    const team = teamQuery.data;
    if (!team) return false;
    const viewerId = uid.toLowerCase();
    const viewer = team.members.find(
      (m) => m.user_id.toLowerCase() === viewerId
    );
    if (viewer?.role !== TeamRole.admin && viewer?.role !== TeamRole.owner) {
      return false;
    }
    const target = memberUserId.toLowerCase();
    return team.members.some((m) => m.user_id.toLowerCase() === target);
  };
}

/** Reactive boolean: true iff the current user owns the current team. */
export function useIsTeamOwner(): Accessor<boolean> {
  const userId = useUserId();
  const teamQuery = useCurrentTeamQuery();
  return () => {
    const uid = userId();
    if (!uid) return false;
    if (!queryReadyGate(teamQuery)) return false;
    const team = teamQuery.data;
    if (!team) return false;
    return (
      team.members.find((member) => member.user_id === uid)?.role ===
      TeamRole.owner
    );
  };
}

export function invalidateUserTeams() {
  queryClient.invalidateQueries({
    queryKey: teamKeys.userTeams.queryKey,
  });
  queryClient.invalidateQueries({
    queryKey: teamKeys.currentTeam.queryKey,
  });
}

/**
 * After the viewer joins a team: their teams, and their billing, which the
 * join changes (a personal plan ends; a paid team pays for their seat).
 */
export function invalidateAfterJoiningTeam() {
  invalidateUserTeams();
  fireAndForget(invalidateUserInfo(), 'team-join');
  fireAndForget(invalidateAiBillingSummary(), 'team-join');
  fireAndForget(invalidateSubscriptionStatus(), 'team-join');
}

export function invalidateTeam(teamId: string) {
  return queryClient.invalidateQueries({
    queryKey: teamKeys.detail(teamId).queryKey,
  });
}

export type TeamVisibility = 'private' | 'public';

export type CreateTeamExtendedRequest = CreateTeamRequest & {
  /** Public `@handle` for the team (separate from internal `slug`). */
  handle?: string;
  /** Profile visibility (`'private'` by default). */
  visibility?: TeamVisibility;
  /** Explicit creator contribution cap in bytes (`0` until consented). */
  storage_contribution_cap_bytes?: number;
};

export type TeamWithRoxMetadata = Team & {
  handle?: string | null;
  visibility?: TeamVisibility | null;
  storage_contribution_cap_bytes?: number | null;
  invite_url?: string | null;
};

const GIGABYTE = 1_000_000_000;

/** Explicit opt-in storage contribution presets from unused personal 1 TB quota. */
export const TEAM_STORAGE_CONTRIBUTION_OPTIONS = [
  { bytes: 0, label: '0 ГБ (не выделять — только базовые 10 ГБ команды)' },
  { bytes: 50 * GIGABYTE, label: '50 ГБ из личного хранилища' },
  { bytes: 100 * GIGABYTE, label: '100 ГБ из личного хранилища' },
  { bytes: 250 * GIGABYTE, label: '250 ГБ из личного хранилища' },
  { bytes: 500 * GIGABYTE, label: '500 ГБ из личного хранилища' },
] as const;

/** Strips surrounding whitespace and leading `@`, then lowercases a team handle. */
export function normalizeTeamHandleInput(raw: string): string {
  return raw.trim().replace(/^@+/, '').toLowerCase();
}

/** Formats the canonical public team profile URL (`https://rox.one/@handle`). */
export function formatTeamProfileUrl(handle: string): string {
  return `https://rox.one/@${normalizeTeamHandleInput(handle)}`;
}

export type PendingTeamCreationOptions = {
  handle?: string;
  visibility?: TeamVisibility;
  storageContributionCapBytes?: number;
};

let pendingTeamCreationOptions: PendingTeamCreationOptions | undefined;

/** Stores optional team creation fields from onboarding until `createTeam` submits. */
export function setPendingTeamCreationOptions(
  options: PendingTeamCreationOptions | undefined
) {
  pendingTeamCreationOptions = options;
}

function consumePendingTeamCreationOptions():
  | PendingTeamCreationOptions
  | undefined {
  const current = pendingTeamCreationOptions;
  pendingTeamCreationOptions = undefined;
  return current;
}

type CreateTeamArgs = CreateTeamExtendedRequest;
type CreateTeamCallbacks = MutationCallbacks<Team, Error, CreateTeamArgs>;

function _useCreateTeamMutation(callbacks?: CreateTeamCallbacks) {
  return useMutation(() => ({
    mutationFn: async (args: CreateTeamArgs) =>
      await throwOnErr(() => authServiceClient.createTeam(args)),

    ...withCallbacks<Team, Error, CreateTeamArgs>(
      {
        onSuccess: () => {
          invalidateUserTeams();
          toast.success(t('settingsTeam.created'));
        },

        onError: (error) => {
          console.error(t('settingsTeam.createFailed'), error);
          toast.failure(t('settingsTeam.createFailed'));
        },
      },
      callbacks
    ),
  }));
}

type PatchTeamArgs = { teamId: string; request: PatchTeamRequest };
type PatchTeamCallbacks = MutationCallbacks<void, Error, PatchTeamArgs>;

export function usePatchTeamMutation(callbacks?: PatchTeamCallbacks) {
  const account = useQueryAccount();
  return useMutation(() => ({
    meta: { queryAccount: account() },
    mutationFn: async ({ request }: PatchTeamArgs, context) => {
      assertQueryAccount(mutationQueryAccount(context));
      await throwOnErr(() => authServiceClient.patchTeam(request));
    },

    ...withCallbacks<void, Error, PatchTeamArgs>(
      {
        onSuccess: (_data, { teamId, request }, _result, context) => {
          if (!isCurrentQueryAccount(mutationQueryAccount(context))) return;
          const access = request.member_crm_access;
          if (access) {
            // The PATCH committed even if the following GET fails. Keep the
            // confirmed preference so the next switch action reverses it.
            const applyAccess = (old: TeamWithMembers | null | undefined) => {
              if (
                old?.team.id !== teamId ||
                old.members.find((member) => member.user_id === access.user_id)
                  ?.role !== TeamRole.member
              )
                return old;
              return {
                ...old,
                crm_member_access: {
                  ...old.crm_member_access,
                  [access.user_id]: access.enabled,
                },
              };
            };
            queryClient.setQueryData<TeamWithMembers | null>(
              teamKeys.detail(teamId).queryKey,
              applyAccess
            );
            queryClient.setQueryData<TeamWithMembers | null>(
              teamKeys.currentTeam.queryKey,
              applyAccess
            );
          }
          const preventBlockedCompletion =
            request.prevent_completing_blocked_tasks;
          if (typeof preventBlockedCompletion === 'boolean') {
            const applyPolicy = (old: TeamWithMembers | null | undefined) => {
              if (old?.team.id !== teamId) return old;
              return {
                ...old,
                team: {
                  ...old.team,
                  prevent_completing_blocked_tasks: preventBlockedCompletion,
                },
              };
            };
            queryClient.setQueryData<TeamWithMembers | null>(
              teamKeys.detail(teamId).queryKey,
              applyPolicy
            );
            queryClient.setQueryData<TeamWithMembers | null>(
              teamKeys.currentTeam.queryKey,
              applyPolicy
            );
          }
          fireAndForget(invalidateTeam(teamId), 'team-settings');
          invalidateUserTeams();
        },

        onError: (error) => {
          console.error(t('settingsTeam.updateFailed'), error);
          toast.failure(t('settingsTeam.updateFailed'));
        },
      },
      callbacks
    ),
  }));
}

type ToggleAutoJoinDomainArgs = { teamId: string };
type ToggleAutoJoinDomainCallbacks = MutationCallbacks<
  ToggleAutoJoinDomainResponse,
  Error,
  ToggleAutoJoinDomainArgs
>;

/** True when the failure is the backend rejecting a generic email provider
 *  domain (e.g. gmail.com) — the one case whose message we show verbatim. */
function isGenericDomainError(error: Error): boolean {
  return (
    error instanceof ThrownResultError &&
    error.errors.some(
      (e) =>
        e.code ===
        ('GENERIC_DOMAIN_NOT_ALLOWED' satisfies ToggleAutoJoinDomainErrorCode)
    )
  );
}

export function useToggleAutoJoinDomainMutation(
  callbacks?: ToggleAutoJoinDomainCallbacks
) {
  return useMutation(() => ({
    mutationFn: async (_args: ToggleAutoJoinDomainArgs) =>
      await throwOnErr(() => authServiceClient.toggleTeamAutoJoinDomain()),

    ...withCallbacks<
      ToggleAutoJoinDomainResponse,
      Error,
      ToggleAutoJoinDomainArgs
    >(
      {
        onSuccess: (data, { teamId }) => {
          // The response carries the authoritative new value — reflect it
          // in the cached team right away so the switch doesn't lag behind
          // the refetch, then invalidate as usual.
          const applyDomain = (old: TeamWithMembers | null | undefined) =>
            old
              ? {
                  ...old,
                  team: {
                    ...old.team,
                    auto_join_domain: data.auto_join_domain ?? null,
                  },
                }
              : old;
          queryClient.setQueryData<TeamWithMembers | null>(
            teamKeys.detail(teamId).queryKey,
            applyDomain
          );
          queryClient.setQueryData<TeamWithMembers | null>(
            teamKeys.currentTeam.queryKey,
            applyDomain
          );
          fireAndForget(invalidateTeam(teamId), 'team-settings');
          invalidateUserTeams();
        },

        onError: (error) => {
          console.error('Failed to toggle team auto-join', error);
          toast.failure(
            isGenericDomainError(error)
              ? error.message
              : t('settingsTeam.autoJoinFailed')
          );
        },
      },
      callbacks
    ),
  }));
}

type ToggleNonAdminInvitesArgs = { teamId: string };
type ToggleNonAdminInvitesCallbacks = MutationCallbacks<
  ToggleNonAdminInvitesResponse,
  Error,
  ToggleNonAdminInvitesArgs
>;

export function useToggleNonAdminInvitesMutation(
  callbacks?: ToggleNonAdminInvitesCallbacks
) {
  return useMutation(() => ({
    mutationFn: async (_args: ToggleNonAdminInvitesArgs) =>
      await throwOnErr(() => authServiceClient.toggleTeamNonAdminInvites()),

    ...withCallbacks<
      ToggleNonAdminInvitesResponse,
      Error,
      ToggleNonAdminInvitesArgs
    >(
      {
        onSuccess: (data, { teamId }) => {
          // The response carries the authoritative new value - reflect it
          // in the cached team right away so the switch doesn't lag behind
          // the refetch, then invalidate as usual.
          const applySetting = (old: TeamWithMembers | null | undefined) =>
            old
              ? {
                  ...old,
                  team: {
                    ...old.team,
                    allow_non_admin_invites: data.allow_non_admin_invites,
                  },
                }
              : old;
          queryClient.setQueryData<TeamWithMembers | null>(
            teamKeys.detail(teamId).queryKey,
            applySetting
          );
          queryClient.setQueryData<TeamWithMembers | null>(
            teamKeys.currentTeam.queryKey,
            applySetting
          );
          fireAndForget(invalidateTeam(teamId), 'team-settings');
          invalidateUserTeams();
        },

        onError: (error) => {
          console.error('Failed to toggle member invites', error);
          toast.failure(t('settingsTeam.memberInvitesFailed'));
        },
      },
      callbacks
    ),
  }));
}

type DeleteTeamArgs = { teamId: string };
type DeleteTeamContext = { previousTeams: Team[] | undefined };
type DeleteTeamCallbacks = MutationCallbacks<
  void,
  Error,
  DeleteTeamArgs,
  DeleteTeamContext
>;

export function useDeleteTeamMutation(callbacks?: DeleteTeamCallbacks) {
  return useMutation(() => ({
    mutationFn: async (_args: DeleteTeamArgs) => {
      await throwOnErr(() => authServiceClient.deleteTeam());
    },

    ...withCallbacks<void, Error, DeleteTeamArgs, DeleteTeamContext>(
      {
        onMutate: async ({ teamId }) => {
          await queryClient.cancelQueries({
            queryKey: teamKeys.userTeams.queryKey,
          });

          const previousTeams = queryClient.getQueryData<Team[]>(
            teamKeys.userTeams.queryKey
          );

          queryClient.setQueryData<Team[]>(teamKeys.userTeams.queryKey, (old) =>
            old?.filter((team) => team.id !== teamId)
          );

          return { previousTeams };
        },

        onSuccess: () => {
          invalidateUserTeams();
          toast.success(t('settingsTeam.deleted'));
        },

        onError: (error, _args, context) => {
          console.error(t('settingsTeam.deleteFailed'), error);
          toast.failure(t('settingsTeam.deleteFailed'));

          if (context?.previousTeams) {
            queryClient.setQueryData(
              teamKeys.userTeams.queryKey,
              context.previousTeams
            );
          }
        },
      },
      callbacks
    ),
  }));
}

type CreateTeamWithInvitesArgs = {
  name: string;
  invites?: { email: string }[];
  /** Whether people on the owner's work domain join automatically. Omitted
   * keeps the server default. */
  allowDomainJoin?: boolean;
  /** Whether to email the owner's same-domain contacts that the team exists.
   * Sent only when `allowDomainJoin` is also `true` and the team got an
   * auto-join domain; the server sends nothing to a team without one. */
  notifyDomain?: boolean;
  /** Optional public `@handle` for the team (separate from internal `slug`). */
  handle?: string;
  /** Initial team visibility (`'private'` by default). */
  visibility?: TeamVisibility;
  /** Explicit creator contribution cap in bytes (`0` until explicitly consented). */
  storageContributionCapBytes?: number;
};
type CreateTeamWithInvitesContext = { previousTeams: Team[] | undefined };

/** The domain notice goes out only when both domain join and the notice were
 * explicitly chosen and the server gave the team an auto-join domain (a
 * personal email domain gets none). The server also sends nothing without
 * one; checking here skips a request that can't send anything. */
export function shouldSendDomainNotice(
  args: Pick<CreateTeamWithInvitesArgs, 'allowDomainJoin' | 'notifyDomain'>,
  team: Pick<Team, 'auto_join_domain'>
): boolean {
  return (
    args.allowDomainJoin === true &&
    args.notifyDomain === true &&
    !!team.auto_join_domain
  );
}
type CreateTeamWithInvitesCallbacks = MutationCallbacks<
  Team,
  Error,
  CreateTeamWithInvitesArgs,
  CreateTeamWithInvitesContext
>;

export function useCreateTeamWithInvitesMutation(
  callbacks?: CreateTeamWithInvitesCallbacks
) {
  return useMutation(() => ({
    mutationFn: async ({
      name,
      invites,
      allowDomainJoin,
      notifyDomain,
      handle,
      visibility,
      storageContributionCapBytes,
    }: CreateTeamWithInvitesArgs) => {
      const pendingOptions = consumePendingTeamCreationOptions();
      const resolvedHandle = normalizeTeamHandleInput(
        handle ?? pendingOptions?.handle ?? ''
      );
      const resolvedVisibility =
        visibility ?? pendingOptions?.visibility ?? 'private';
      const resolvedStorageCap =
        storageContributionCapBytes ??
        pendingOptions?.storageContributionCapBytes ??
        0;

      const payload: CreateTeamExtendedRequest = {
        name,
        allow_domain_join: allowDomainJoin,
        ...(resolvedHandle ? { handle: resolvedHandle } : {}),
        visibility: resolvedVisibility,
        storage_contribution_cap_bytes: resolvedStorageCap,
      };

      const team = await throwOnErr(() =>
        authServiceClient.createTeam(payload)
      );

      if (invites && invites.length > 0) {
        await throwOnErr(() => authServiceClient.inviteToTeam({ invites }));
      }

      // After the invites, so invitees aren't also sent the notice. The
      // team already exists, so a failed notice doesn't fail creation.
      if (shouldSendDomainNotice({ allowDomainJoin, notifyDomain }, team)) {
        const notice = await catchToResult(() =>
          throwOnErr(() => authServiceClient.sendTeamDomainNotice())
        );
        if (notice.isErr()) {
          console.error('Failed to send team domain notice', notice);
        }
      }

      return team;
    },

    ...withCallbacks<
      Team,
      Error,
      CreateTeamWithInvitesArgs,
      CreateTeamWithInvitesContext
    >(
      {
        onMutate: async ({ name }) => {
          await queryClient.cancelQueries({
            queryKey: teamKeys.userTeams.queryKey,
          });

          const previousTeams = queryClient.getQueryData<Team[]>(
            teamKeys.userTeams.queryKey
          );

          const userInfo = queryClient.getQueryData<{ userId: string }>(
            authKeys.userInfo.queryKey
          );

          if (userInfo?.userId) {
            const optimisticTeam: Team = {
              id: `optimistic-${Date.now()}`,
              name,
              slug: 'MACRO', // optimisitc slug
              owner_id: userInfo.userId,
              crm_enabled: false,
              auto_join_domain: null,
              enterprise: false,
              allow_non_admin_invites: true,
              prevent_completing_blocked_tasks: false,
              default_link_share: 'TEAM',
            };

            queryClient.setQueryData<Team[]>(
              teamKeys.userTeams.queryKey,
              (old) => (old ? [...old, optimisticTeam] : [optimisticTeam])
            );
          }

          return { previousTeams };
        },

        onSuccess: (_team, { invites }) => {
          invalidateUserTeams();
          const hasInvites = invites && invites.length > 0;
          toast.success(
            hasInvites
              ? t('settingsTeam.createdInvited')
              : t('settingsTeam.created')
          );
        },

        onError: (error, _args, context) => {
          console.error(t('settingsTeam.createFailed'), error);
          toast.failure(t('settingsTeam.createFailed'));

          if (context?.previousTeams) {
            queryClient.setQueryData(
              teamKeys.userTeams.queryKey,
              context.previousTeams
            );
          }
        },
      },
      callbacks
    ),
  }));
}
