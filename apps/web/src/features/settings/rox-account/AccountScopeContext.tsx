import { t } from '@app/lib/i18n';
import { useEmail, useUserId } from '@core/context/user';
import { fireAndForget } from '@core/util/fireAndForget';
import UserIcon from '@icon/system/regular/user.svg';
import UsersThreeIcon from '@icon/system/regular/users-three.svg';
import { useCurrentTeamQuery, useUserTeamsQuery } from '@queries/team/teams';
import type { Team } from '@service-auth/generated/schemas/team';
import type { TeamWithMembers } from '@service-auth/generated/schemas/teamWithMembers';
import { Button, cn } from '@ui';
import {
  type Accessor,
  createComputed,
  createContext,
  createEffect,
  createMemo,
  createSignal,
  For,
  onCleanup,
  type ParentProps,
  Show,
  untrack,
  useContext,
} from 'solid-js';
import {
  createHttpRoxAccountClient,
  type RoxAccountClient,
  type ScopeRequestContext,
} from './api';
import type { AccountIdentity, AccountScopeKind, TeamSummary } from './types';

export type AccountScopeContextValue = {
  account: Accessor<AccountIdentity>;
  scopeKind: Accessor<AccountScopeKind>;
  activeTeam: Accessor<TeamSummary | undefined>;
  /** Monotonic key that changes on every account or Personal <-> Team switch. */
  scopeEpoch: Accessor<number>;
  /** Composite key identifying the exact active owner + scope. */
  scopeKey: Accessor<string>;
  client: Accessor<RoxAccountClient>;
  switchToPersonal: () => void;
  switchToTeam: (teamId?: string) => void;
  /** Switches active account (e.g. account change / re-auth), immediately purging all caches & drafts. */
  switchAccount: (nextAccount: AccountIdentity) => void;
  /** Register a cleanup hook invoked synchronously whenever account or scope changes. */
  registerScopeReset: (listener: () => void) => () => void;
  /** Creates a generation-fenced AbortController registered with the active scope. */
  beginScopedRequest: () => {
    epoch: number;
    context: ScopeRequestContext;
    finish: () => void;
  };
  /** Read/write scoped in-memory cache that is wiped immediately on switch. */
  readCache: <T>(key: string) => T | undefined;
  writeCache: <T>(key: string, epoch: number, value: T) => boolean;
  invalidateCache: (key?: string) => void;
};

const AccountScopeContext = createContext<AccountScopeContextValue>();

const SCOPE_TAB_CLASS =
  'flex min-h-8 min-w-0 items-center justify-center gap-1.5 rounded-md px-2 py-1.5 text-xs transition-colors outline-none focus-visible:ring-2 focus-visible:ring-accent touch:min-h-11';

type TeamWithOptionalRole = Team & {
  role?: unknown;
  viewerRole?: unknown;
  viewer_role?: unknown;
  membership?: { role?: unknown } | null;
};

function normalizeTeamRole(raw: unknown): TeamSummary['role'] | undefined {
  if (raw === 'owner' || raw === 'admin' || raw === 'member') {
    return raw;
  }
  return undefined;
}

/**
 * Resolves the signed-in user's team role using least privilege:
 * prefers explicit membership/team role, grants `'owner'` when `owner_id`
 * matches the signed-in user, and defaults to `'member'`.
 */
function resolveTeamRole(
  team: TeamWithOptionalRole,
  userId: string | undefined,
  currentTeam: TeamWithMembers | null | undefined
): TeamSummary['role'] {
  if (userId && currentTeam && currentTeam.team.id === team.id) {
    const member = currentTeam.members.find((m) => m.user_id === userId);
    const memberRole = normalizeTeamRole(member?.role);
    if (memberRole) return memberRole;
  }

  const explicitRole =
    normalizeTeamRole(team.role) ??
    normalizeTeamRole(team.viewerRole) ??
    normalizeTeamRole(team.viewer_role) ??
    normalizeTeamRole(team.membership?.role);
  if (explicitRole) return explicitRole;

  if (userId && team.owner_id === userId) {
    return 'owner';
  }

  return 'member';
}

/**
 * Default fallback identity bridged from Rox's existing auth/team contexts
 * when `AccountScopeProvider` is mounted inside the main app shell.
 */
function useAppDerivedIdentity(): Accessor<AccountIdentity> {
  const userId = useUserId();
  const email = useEmail();
  const teamsQuery = useUserTeamsQuery();
  const currentTeamQuery = useCurrentTeamQuery();

  return createMemo<AccountIdentity>(() => {
    const rawUserId = userId();
    const id = rawUserId ?? 'anonymous';
    const mail = email() ?? '';
    const handleBase = (mail.split('@')[0] || 'member')
      .toLowerCase()
      .replace(/[^a-z0-9._-]/g, '');
    const currentTeam = currentTeamQuery.isSuccess
      ? currentTeamQuery.data
      : undefined;
    const teams: TeamSummary[] =
      teamsQuery.isSuccess && Array.isArray(teamsQuery.data)
        ? teamsQuery.data.map((team) => ({
            id: team.id,
            name: team.name,
            handle:
              team.slug ?? team.name.toLowerCase().replace(/[^a-z0-9-]/g, ''),
            role: resolveTeamRole(team, rawUserId, currentTeam),
          }))
        : [];
    return {
      accountId: id,
      displayName: mail ? mail.split('@')[0] : t('settingsNav.yourAccount'),
      handle: handleBase || 'member',
      externalSignInEmail: mail,
      teams,
    };
  });
}

export type AccountScopeProviderProps = ParentProps<{
  /** Optional controlled identity (used in tests and standalone hosts). */
  account?: Accessor<AccountIdentity>;
  initialScope?: AccountScopeKind;
  initialTeamId?: string;
  client?: RoxAccountClient;
}>;

/**
 * Provides Personal <-> Team scope switching and strict cross-account /
 * cross-scope cache & draft isolation (T22).
 */
export function AccountScopeProvider(props: AccountScopeProviderProps) {
  const appIdentity = props.account ? undefined : useAppDerivedIdentity();
  const [overrideAccount, setOverrideAccount] = createSignal<
    AccountIdentity | undefined
  >(undefined);

  const account = createMemo<AccountIdentity>(() => {
    const overridden = overrideAccount();
    if (overridden) return overridden;
    if (props.account) return props.account();
    return (
      appIdentity?.() ?? {
        accountId: 'anonymous',
        displayName: '',
        handle: '',
        externalSignInEmail: '',
        teams: [],
      }
    );
  });

  const [scopeKind, setScopeKind] = createSignal<AccountScopeKind>(
    props.initialScope ?? 'personal'
  );
  const [selectedTeamId, setSelectedTeamId] = createSignal<string | undefined>(
    props.initialTeamId
  );
  const [scopeEpoch, setScopeEpoch] = createSignal(1);

  const activeClient = createMemo(
    () => props.client ?? createHttpRoxAccountClient()
  );

  // Scoped cache & active requests are strictly cleared on every account or scope transition.
  const cache = new Map<string, unknown>();
  const activeControllers = new Set<AbortController>();
  const resetListeners = new Set<() => void>();

  const purgeScopeState = () => {
    // 1. Immediately abort every in-flight request from the previous owner/scope.
    for (const controller of activeControllers) {
      controller.abort();
    }
    activeControllers.clear();

    // 2. Immediately purge all bound query caches so previous owner data never leaks.
    cache.clear();

    // 3. Increment monotonic epoch so late promises from prior scope are ignored.
    setScopeEpoch((prev) => prev + 1);

    // 4. Synchronously reset all unfinished drafts & ephemeral secrets.
    for (const listener of resetListeners) {
      listener();
    }
  };

  // Detect external account changes (e.g. reactive account prop or auth switch)
  // and immediately purge caches, in-flight requests, and unfinished drafts.
  // A computed, not an effect, so queries see the new owner and epoch together
  // instead of asking once for each.
  let lastAccountId = account().accountId;
  createComputed(() => {
    const current = account();
    if (current.accountId !== lastAccountId) {
      lastAccountId = current.accountId;
      // Default back to personal scope on account change so a new user never
      // lands inside the previous user's team context.
      setScopeKind('personal');
      setSelectedTeamId(current.teams[0]?.id);
      purgeScopeState();
    }
  });

  onCleanup(() => {
    for (const controller of activeControllers) {
      controller.abort();
    }
    activeControllers.clear();
    cache.clear();
  });

  const activeTeam = createMemo<TeamSummary | undefined>(() => {
    const teams = account().teams;
    if (teams.length === 0) return undefined;
    const chosenId = selectedTeamId();
    return teams.find((team) => team.id === chosenId) ?? teams[0];
  });

  const scopeKey = createMemo(() => {
    const acct = account().accountId;
    if (scopeKind() === 'team') {
      const team = activeTeam();
      return `${acct}:team:${team?.id ?? 'none'}`;
    }
    return `${acct}:personal`;
  });

  const switchToPersonal = () => {
    if (scopeKind() === 'personal') return;
    setScopeKind('personal');
    purgeScopeState();
  };

  const switchToTeam = (teamId?: string) => {
    const teams = account().teams;
    const nextTeamId = teamId ?? activeTeam()?.id ?? teams[0]?.id;
    if (scopeKind() === 'team' && selectedTeamId() === nextTeamId) return;
    setSelectedTeamId(nextTeamId);
    setScopeKind('team');
    purgeScopeState();
  };

  const switchAccount = (nextAccount: AccountIdentity) => {
    lastAccountId = nextAccount.accountId;
    setOverrideAccount(nextAccount);
    setScopeKind('personal');
    setSelectedTeamId(nextAccount.teams[0]?.id);
    purgeScopeState();
  };

  const registerScopeReset = (listener: () => void) => {
    resetListeners.add(listener);
    return () => {
      resetListeners.delete(listener);
    };
  };

  const beginScopedRequest = () => {
    const epoch = scopeEpoch();
    const controller = new AbortController();
    activeControllers.add(controller);
    const context: ScopeRequestContext = {
      accountId: account().accountId,
      scopeKind: scopeKind(),
      teamId: scopeKind() === 'team' ? activeTeam()?.id : undefined,
      signal: controller.signal,
    };
    return {
      epoch,
      context,
      finish: () => {
        activeControllers.delete(controller);
      },
    };
  };

  const readCache = <T,>(key: string): T | undefined =>
    cache.get(key) as T | undefined;

  const writeCache = <T,>(key: string, epoch: number, value: T): boolean => {
    if (epoch !== scopeEpoch()) return false;
    cache.set(key, value);
    return true;
  };

  const invalidateCache = (key?: string) => {
    if (key) {
      cache.delete(key);
    } else {
      cache.clear();
    }
  };

  const value: AccountScopeContextValue = {
    account,
    scopeKind,
    activeTeam,
    scopeEpoch,
    scopeKey,
    client: activeClient,
    switchToPersonal,
    switchToTeam,
    switchAccount,
    registerScopeReset,
    beginScopedRequest,
    readCache,
    writeCache,
    invalidateCache,
  };

  return (
    <AccountScopeContext.Provider value={value}>
      {props.children}
    </AccountScopeContext.Provider>
  );
}

/**
 * Returns the active `AccountScopeContextValue`, or throws if used outside
 * `AccountScopeProvider`.
 */
export function useAccountScope(): AccountScopeContextValue {
  const ctx = useContext(AccountScopeContext);
  if (!ctx) {
    throw new Error('useAccountScope must be used within AccountScopeProvider');
  }
  return ctx;
}

/** Safe optional accessor for components that may mount outside a provider. */
export function useOptionalAccountScope():
  | AccountScopeContextValue
  | undefined {
  return useContext(AccountScopeContext);
}

/**
 * Form draft signal that is guaranteed to reset synchronously whenever the
 * signed-in account changes or the user switches between Personal and Team.
 */
export function useScopedDraft<T>(
  initialValue: () => T
): [Accessor<T>, (next: T | ((prev: T) => T)) => void, () => void] {
  const scope = useOptionalAccountScope();
  const [value, setValue] = createSignal<T>(initialValue());

  const reset = () => {
    setValue(() => initialValue());
  };

  if (scope) {
    const unregister = scope.registerScopeReset(reset);
    onCleanup(unregister);
  }

  return [value, setValue, reset];
}

export type ScopedQueryResult<T> = {
  data: Accessor<T | undefined>;
  loading: Accessor<boolean>;
  error: Accessor<{ message: string; referenceCode: string } | undefined>;
  refetch: () => void;
  mutateLocal: (next: T) => void;
};

/**
 * Scope- and account-fenced async loader. Immediately clears data when the
 * active account or Personal <-> Team scope changes, aborts in-flight calls,
 * and drops late responses from previous generations.
 */
export function useScopedQuery<T>(
  cacheKey: Accessor<string>,
  loader: (ctx: ScopeRequestContext) => Promise<T>,
  options: { enabled?: Accessor<boolean> } = {}
): ScopedQueryResult<T> {
  const scope = useAccountScope();
  const [data, setData] = createSignal<T | undefined>(undefined);
  const [loading, setLoading] = createSignal(false);
  const [error, setError] = createSignal<
    { message: string; referenceCode: string } | undefined
  >(undefined);
  const [reloadNonce, setReloadNonce] = createSignal(0);

  const unregister = scope.registerScopeReset(() => {
    setData(undefined);
    setError(undefined);
    setLoading(true);
  });
  onCleanup(unregister);

  createEffect(() => {
    const epoch = scope.scopeEpoch();
    const key = `${scope.scopeKey()}:${cacheKey()}`;
    const enabled = options.enabled ? options.enabled() : true;
    const nonce = reloadNonce();
    scope.client();
    // A new team id changes the key without a new epoch or an abort.
    let superseded = false;
    onCleanup(() => {
      superseded = true;
    });

    if (!enabled) {
      setData(undefined);
      setError(undefined);
      setLoading(false);
      return;
    }

    const cached = scope.readCache<T>(key);
    if (cached !== undefined && nonce === 0) {
      setData(() => cached);
      setError(undefined);
      setLoading(false);
      return;
    }

    setData(undefined);
    setError(undefined);
    setLoading(true);

    // Untracked: the identity is a new object each time its queries settle, and
    // that must not repeat a request for the same owner.
    const request = untrack(scope.beginScopedRequest);
    const isStale = () =>
      superseded ||
      request.context.signal.aborted ||
      scope.scopeEpoch() !== epoch;
    const run = async () => {
      try {
        const result = await loader(request.context);
        if (isStale()) return;
        scope.writeCache(key, epoch, result);
        setData(() => result);
        setError(undefined);
      } catch (err) {
        if (isStale()) return;
        const typed = err as Error & { referenceCode?: string };
        setData(undefined);
        setError({
          message: typed?.message || t('roxAccount.statusError'),
          referenceCode:
            typed?.referenceCode ||
            `ROX-${Date.now().toString(36).toUpperCase()}`,
        });
      } finally {
        request.finish();
        if (!superseded && scope.scopeEpoch() === epoch) {
          setLoading(false);
        }
      }
    };

    fireAndForget(untrack(run), 'rox-account-query');
  });

  const refetch = () => {
    scope.invalidateCache(`${scope.scopeKey()}:${cacheKey()}`);
    setReloadNonce((n) => n + 1);
  };

  const mutateLocal = (next: T) => {
    const epoch = scope.scopeEpoch();
    scope.writeCache(`${scope.scopeKey()}:${cacheKey()}`, epoch, next);
    setData(() => next);
  };

  return { data, loading, error, refetch, mutateLocal };
}

/**
 * Personal / Team switcher for the settings pages whose data belongs to an
 * owner: overview, privacy, security, storage, model keys and usage, contacts.
 * Supports full keyboard navigation (`role="tablist"`).
 */
export function ScopeSwitcher(props: {
  compact?: boolean;
  onCreateTeam?: () => void;
  onJoinTeam?: () => void;
  class?: string;
}) {
  const scope = useAccountScope();
  const teams = () => scope.account().teams;
  const hasTeam = () => teams().length > 0;
  const activeTeam = () => scope.activeTeam();
  const isTeamScope = () => scope.scopeKind() === 'team' && hasTeam();

  let personalTabRef: HTMLButtonElement | undefined;
  let teamTabRef: HTMLButtonElement | undefined;

  const activeScopeName = () =>
    (isTeamScope() && activeTeam()?.name) || t('roxAccount.scopePersonal');

  const handleTabKeyDown = (event: KeyboardEvent) => {
    if (!hasTeam()) return;
    if (
      event.key === 'ArrowRight' ||
      event.key === 'ArrowDown' ||
      event.key === 'ArrowLeft' ||
      event.key === 'ArrowUp'
    ) {
      event.preventDefault();
      if (isTeamScope()) {
        scope.switchToPersonal();
        personalTabRef?.focus();
      } else {
        scope.switchToTeam(activeTeam()?.id);
        teamTabRef?.focus();
      }
    } else if (event.key === 'Home') {
      event.preventDefault();
      scope.switchToPersonal();
      personalTabRef?.focus();
    } else if (event.key === 'End') {
      event.preventDefault();
      scope.switchToTeam(activeTeam()?.id);
      teamTabRef?.focus();
    }
  };

  return (
    <div
      data-rox-scope-switcher
      data-scope-kind={isTeamScope() ? 'team' : 'personal'}
      class={cn(
        'flex flex-col gap-2 rounded-xl',
        !props.compact && 'border border-edge-muted bg-panel p-2.5',
        props.class
      )}
    >
      <div
        role="tablist"
        aria-label={t('roxAccount.scopeSwitcherLabel')}
        title={t('roxAccount.scopeSwitcherHint')}
        class="grid grid-cols-2 gap-1 rounded-lg bg-ink/5 p-0.5"
        onKeyDown={handleTabKeyDown}
      >
        <button
          ref={personalTabRef}
          type="button"
          role="tab"
          aria-selected={!isTeamScope()}
          tabIndex={!isTeamScope() ? 0 : -1}
          onClick={() => scope.switchToPersonal()}
          class={cn(
            SCOPE_TAB_CLASS,
            !isTeamScope()
              ? 'bg-panel text-ink shadow-xs'
              : 'text-ink-muted hover:bg-hover hover:text-ink'
          )}
        >
          <UserIcon aria-hidden="true" class="size-3.5 shrink-0" />
          <span class="truncate">{t('roxAccount.scopePersonal')}</span>
        </button>
        <Show
          when={hasTeam()}
          fallback={
            <button
              type="button"
              role="tab"
              aria-selected={false}
              disabled
              tabIndex={-1}
              class={cn(
                SCOPE_TAB_CLASS,
                'cursor-not-allowed text-ink-extra-muted'
              )}
            >
              <UsersThreeIcon aria-hidden="true" class="size-3.5 shrink-0" />
              <span class="truncate">{t('roxAccount.scopeTeam')}</span>
            </button>
          }
        >
          <button
            ref={teamTabRef}
            type="button"
            role="tab"
            aria-selected={isTeamScope()}
            tabIndex={isTeamScope() ? 0 : -1}
            title={activeTeam()?.name}
            onClick={() => scope.switchToTeam(activeTeam()?.id)}
            class={cn(
              SCOPE_TAB_CLASS,
              isTeamScope()
                ? 'bg-panel text-ink shadow-xs'
                : 'text-ink-muted hover:bg-hover hover:text-ink'
            )}
          >
            <UsersThreeIcon aria-hidden="true" class="size-3.5 shrink-0" />
            <span class="truncate">
              {activeTeam()?.name ?? t('roxAccount.scopeTeam')}
            </span>
          </button>
        </Show>
      </div>

      <Show when={hasTeam() && teams().length > 1 && isTeamScope()}>
        <select
          aria-label={t('roxAccount.scopeTeam')}
          class="settings-input w-full text-xs"
          value={activeTeam()?.id ?? ''}
          onChange={(event) => scope.switchToTeam(event.currentTarget.value)}
        >
          <For each={teams()}>
            {(team) => <option value={team.id}>{team.name}</option>}
          </For>
        </select>
      </Show>

      <div data-rox-scope-status aria-live="polite" class="sr-only">
        {t('roxAccount.scopeActiveContext', { scope: activeScopeName() })}
      </div>

      <Show when={!hasTeam()}>
        <div class="flex flex-wrap items-center gap-1.5 pt-0.5">
          <span class="text-xs text-ink-extra-muted">
            {t('roxAccount.scopeNoTeamHint')}
          </span>
          <div class="ml-auto flex items-center gap-1.5">
            <Button
              variant="secondary"
              size="sm"
              onClick={() => props.onCreateTeam?.()}
            >
              {t('roxAccount.scopeCreateTeam')}
            </Button>
            <Button
              variant="ghost"
              size="sm"
              onClick={() => props.onJoinTeam?.()}
            >
              {t('roxAccount.scopeJoinTeam')}
            </Button>
          </div>
        </div>
      </Show>
    </div>
  );
}
