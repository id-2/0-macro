import { ViewShell } from '@app/components/view-shell';
import { ViewSkeleton } from '@app/components/view-shell/ViewSkeleton';
import { t } from '@app/lib/i18n';
import { useBeforeLeave } from '@app/lib/split-router';
import { usePending } from '@app/observability/flow';
import { useSplitPanel } from '@components/app/split-layout/layoutUtils';
import {
  usePageViewTracking,
  withAuth,
} from '@components/app/split-layout/split-router/app-route-shell';
import { SplitPanel } from '@components/app/split-panel';
import { useSettingsState } from '@core/constant/SettingsState';
import { getDisplayName, tryMacroId } from '@core/user';
import { idToDisplayName } from '@core/user/util';
import { fireAndForget } from '@core/util/fireAndForget';
import { lazy } from '@core/util/lazy';
import { useUserNames } from '@queries/auth';
import { isCurrentQueryAccount } from '@queries/auth/account-scope';
import { useQueryAccount } from '@queries/auth/use-query-account';
import { useCurrentTeamQuery } from '@queries/team/teams';
import {
  createMemo,
  createSignal,
  Match,
  onCleanup,
  Show,
  Suspense,
  Switch,
} from 'solid-js';
import { VaultBlockedState } from './components/vault-blocked-state';
import { PasswordsProvider } from './context/passwords-context';
import { createAgentRequestSource } from './queries/agent-requests';
import { createSessionImportResume } from './queries/import-resume';
import { passwordRecipients } from './queries/recipients';
import { createPasswordSource } from './queries/source';
import {
  focusFromParams,
  type PasswordsFocus,
  VaultView,
} from './views/vault-view';

// The team creation dialog of team settings, loaded when it is first opened.
// ast-grep-ignore: tsx-route-views-static-view -- Only opened from the no-team fallback when creating a first team; keeps settings/Team off the Passwords route chunk.
const CreateTeamDialog = lazy(async () => ({
  default: (await import('@app/features/settings/Team')).CreateTeamDialog,
}));

function PasswordsSkeleton() {
  return (
    <ViewShell.Root
      class="h-full min-h-0"
      asidePreferenceKey="passwords"
      aside={{ preserveDuringResize: false }}
      main={{ preferredWidth: 480 }}
      resizable
    >
      <ViewSkeleton.Sidebar
        title={t('passwords.title')}
        createLabel={t('passwords.newItem')}
      >
        <ViewSkeleton.Rows label={t('passwords.loading')} class="mt-3" />
      </ViewSkeleton.Sidebar>
      <ViewSkeleton.Main
        title={t('passwords.all')}
        controls={[t('passwords.newItem'), 1]}
        searchPlaceholder={t('passwords.search')}
      >
        <ViewSkeleton.Rows label={t('passwords.loading')} class="px-2" />
      </ViewSkeleton.Main>
    </ViewShell.Root>
  );
}

/**
 * An account without a team: how to start, with both ways to get a team.
 * "Create a team" opens the dialog team settings uses; a created team
 * refreshes the team query, and the vault of that team opens. No Passwords
 * request is sent and no vault is created while this shows.
 */
function NoTeamState(props: { onOpenTeamSettings: () => void }) {
  const [creatingTeam, setCreatingTeam] = createSignal(false);
  return (
    <>
      <VaultBlockedState
        reason="noTeam"
        onCreateTeam={() => setCreatingTeam(true)}
        onOpenTeamSettings={props.onOpenTeamSettings}
      />
      {/* Its own boundary: loading the dialog never swaps the panel for the
          skeleton. */}
      <Show when={creatingTeam()}>
        <Suspense>
          <CreateTeamDialog open onClose={() => setCreatingTeam(false)} />
        </Suspense>
      </Show>
    </>
  );
}

/**
 * Passwords for every signed-in account. The team decides which vault opens,
 * never whether the view exists: an account without a team is told how to
 * start, and no vault is created for it.
 */
function PasswordsTeamView() {
  const team = useCurrentTeamQuery();
  const names = useUserNames({
    userIds: () =>
      team.isPending
        ? []
        : (team.data?.members ?? []).map((member) => member.user_id),
  });
  const recipients = createMemo(() =>
    passwordRecipients(
      team.isPending ? undefined : team.data,
      names().flatMap(({ name }) => (name ? [name] : [])),
      idToDisplayName
    )
  );
  usePageViewTracking('passwords');
  usePending('passwords.team', () => team.isLoading);
  usePending('passwords.recipients', () =>
    names().some((name) => name.loading)
  );
  const account = useQueryAccount();
  // Remount the vault, and drop its drafts, whenever the viewer's account,
  // sign-in session or team changes; nothing carries across viewers.
  const scope = createMemo(
    () => {
      const viewer = account();
      const teamId = team.isPending ? undefined : team.data?.team.id;
      return viewer && teamId
        ? {
            account: viewer,
            teamId,
            key: `${viewer.userId}:${viewer.session}:${teamId}`,
          }
        : undefined;
    },
    undefined,
    { equals: (previous, next) => previous?.key === next?.key }
  );
  let guard: () => Promise<boolean> = async () => true;
  useBeforeLeave(() => guard());
  // Accepting an invitation lives in team settings.
  const { openSettings } = useSettingsState();
  const openTeamSettings = () => openSettings('Team');
  // A notification opens Passwords on one of its items; a request for another
  // team than the viewer's current one opens the vault without a selection.
  const panel = useSplitPanel();
  let focusRequests = 0;
  const focus = createMemo((): PasswordsFocus | undefined => {
    const content = panel?.handle.content();
    if (content?.type !== 'component' || content.id !== 'passwords') return;
    return focusFromParams(content.params, scope()?.teamId, ++focusRequests);
  });
  return (
    // One panel frame for every state: loading, no team, failure and vault.
    <SplitPanel.Root>
      <SplitPanel.Body>
        <Suspense fallback={<PasswordsSkeleton />}>
          <Show
            when={scope()}
            keyed
            fallback={
              // A failed team reload keeps what the last answer said, so only
              // a team that never loaded reads as failed.
              <Switch>
                <Match when={team.isPending || !account()}>
                  <PasswordsSkeleton />
                </Match>
                <Match when={team.isError && team.data === undefined}>
                  <VaultBlockedState
                    reason="failed"
                    onRetry={() => fireAndForget(team.refetch(), 'passwords')}
                  />
                </Match>
                <Match when={true}>
                  <NoTeamState onOpenTeamSettings={openTeamSettings} />
                </Match>
              </Switch>
            }
          >
            {(current) => {
              // Ends with this viewer: in-flight requests stop, including any
              // waiting on a session refresh.
              const viewer = new AbortController();
              onCleanup(() => viewer.abort());
              const isCurrent = () => isCurrentQueryAccount(current.account);
              return (
                <PasswordsProvider
                  value={{
                    scope: {
                      key: current.key,
                      isCurrent: () => !viewer.signal.aborted && isCurrent(),
                    },
                    source: createPasswordSource(current.teamId, {
                      isCurrent,
                      signal: viewer.signal,
                    }),
                    recipients,
                    recipientsLoading: () =>
                      team.isLoading || names().some((name) => name.loading),
                    recipientsError: () =>
                      team.isError ||
                      names().some((name) => Boolean(name.error)),
                    writeClipboard: (value) =>
                      navigator.clipboard.writeText(value),
                    displayName: (accountId) =>
                      getDisplayName(tryMacroId(accountId)),
                    // The parser and its worker load only when a file is chosen.
                    parseExport: async (file) =>
                      (
                        await import('@core/password-import/client')
                      ).parseExportFile(file),
                    importResume: createSessionImportResume(),
                  }}
                >
                  <VaultView
                    onGuard={(next) => {
                      guard = next;
                    }}
                    agentRequests={createAgentRequestSource(current.teamId, {
                      isCurrent,
                      signal: viewer.signal,
                    })}
                    focus={focus()}
                    onOpenTeamSettings={openTeamSettings}
                  />
                </PasswordsProvider>
              );
            }}
          </Show>
        </Suspense>
      </SplitPanel.Body>
    </SplitPanel.Root>
  );
}

export const PasswordsRouteView = withAuth(PasswordsTeamView);
