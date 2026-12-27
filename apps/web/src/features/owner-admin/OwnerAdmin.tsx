import { useParams } from '@app/lib/split-router';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button } from '@ui/components/Button';
import {
  type Accessor,
  createContext,
  createEffect,
  createMemo,
  createSignal,
  For,
  type JSX,
  Match,
  onCleanup,
  type ParentProps,
  Show,
  Switch,
  untrack,
  useContext,
} from 'solid-js';
import { Admins } from './Admins';
import { AllocationsMatrix } from './AllocationsMatrix';
import { Audit } from './Audit';
import { Capacity } from './Capacity';
import {
  createHttpOwnerAdminClient,
  describeOwnerError,
  newCommandId,
  type OwnerAdminClient,
  type OwnerAssertion,
  type OwnerCommand,
  type OwnerPreview,
  type OwnerReceipt,
  type OwnerRequestContext,
  type OwnerSudoPreview,
} from './client';
import { Directory } from './Directory';
import { FeedCms } from './feed-cms/FeedCms';
import { Keys } from './Keys';
import { Limits } from './Limits';
import { Monitoring } from './Monitoring';
import { OwnerOverview } from './Overview';
import { Services } from './Services';
import { SupplyPools } from './SupplyPools';
import { TeamLimits } from './TeamLimits';
import { Usage } from './Usage';

// ---------------------------------------------------------------------------
// Sections. Only the section slug travels in the route; object selection uses
// opaque in-memory keys and never touches the URL (no personal data in URL).
// ---------------------------------------------------------------------------

export const OWNER_SECTIONS = [
  'overview',
  'supply',
  'allocations',
  'team_limits',
  'admins',
  'people',
  'companies',
  'teams',
  'spaces',
  'keys',
  'rules',
  'feed',
  'spend',
  'capacity',
  'services',
  'audit',
  'grafana',
] as const;

export type OwnerSection = (typeof OWNER_SECTIONS)[number];

const SECTION_LABELS: Record<OwnerSection, string> = {
  overview: 'Обзор',
  supply: 'Источники и пулы',
  allocations: 'Нарезка лимитов',
  team_limits: 'Лимиты команд',
  admins: 'Доступ в админку',
  people: 'Люди',
  companies: 'Компании',
  teams: 'Команды',
  spaces: 'Пространства',
  keys: 'Ключи',
  rules: 'Правила',
  feed: 'Новостная лента',
  spend: 'Расход',
  capacity: 'Мощность',
  services: 'Сервисы',
  audit: 'Журнал',
  grafana: 'Мониторинг (Grafana)',
};

type OwnerNavigationGroup = {
  label: string;
  sections: readonly [OwnerSection, ...OwnerSection[]];
};

const OWNER_NAVIGATION: readonly [
  OwnerNavigationGroup,
  ...OwnerNavigationGroup[],
] = [
  { label: SECTION_LABELS.overview, sections: ['overview'] },
  { label: SECTION_LABELS.supply, sections: ['supply'] },
  {
    label: SECTION_LABELS.allocations,
    sections: ['allocations', 'team_limits'],
  },
  { label: SECTION_LABELS.people, sections: ['people'] },
  { label: 'Команды и компании', sections: ['teams', 'companies', 'spaces'] },
  { label: SECTION_LABELS.rules, sections: ['rules'] },
  { label: SECTION_LABELS.feed, sections: ['feed'] },
  { label: 'Расход и мощность', sections: ['spend', 'capacity'] },
  { label: 'Сервисы и ключи', sections: ['services', 'keys', 'admins'] },
  { label: SECTION_LABELS.audit, sections: ['audit'] },
  { label: SECTION_LABELS.grafana, sections: ['grafana'] },
];

export function isOwnerSection(
  value: string | undefined
): value is OwnerSection {
  return (OWNER_SECTIONS as readonly string[]).includes(value ?? '');
}

// ---------------------------------------------------------------------------
// Owner session scope. Mirrors the AccountScopeContext isolation discipline
// (abort in-flight, purge caches, bump epoch, reset drafts) WITHOUT inheriting
// any cabinet authority: the only credential here is the owner CSRF token.
// ---------------------------------------------------------------------------

export type OwnerAdmission =
  | { state: 'loading' }
  | { state: 'admitted'; ownerAccountId: string }
  | { state: 'denied'; message: string; code: string };

export type OwnerAdminContextValue = {
  client: Accessor<OwnerAdminClient>;
  admission: Accessor<OwnerAdmission>;
  csrf: Accessor<string | undefined>;
  sudoExpiresAt: Accessor<number>;
  activateSudo: () => Promise<void>;
  allocationTarget: Accessor<
    { view: 'pool' | 'account'; id: string } | undefined
  >;
  openAllocations: (view: 'pool' | 'account', id: string) => void;
  /** Monotonic key: every session/object switch that must discard late data. */
  epoch: Accessor<number>;
  beginRequest: () => {
    epoch: number;
    context: OwnerRequestContext;
    finish: () => void;
    abort: () => void;
  };
  /** Synchronously abort everything and wipe all owner data (logout/close). */
  closeSession: () => void;
  section: Accessor<OwnerSection>;
  setSection: (next: OwnerSection) => void;
  interval: Accessor<'24h' | '7d' | '30d'>;
  setInterval: (next: '24h' | '7d' | '30d') => void;
  timezone: Accessor<string>;
  freshness: Accessor<string | undefined>;
  setFreshness: (next: string | undefined) => void;
  /** Register a cleanup hook invoked synchronously on session/section switch. */
  registerReset: (listener: () => void) => () => void;
};

const OwnerAdminContext = createContext<OwnerAdminContextValue>();

export type OwnerAdminProviderProps = ParentProps<{
  client?: OwnerAdminClient;
  initialSection?: OwnerSection;
}>;

export function OwnerAdminProvider(props: OwnerAdminProviderProps) {
  const [client] = createSignal<OwnerAdminClient>(
    props.client ?? createHttpOwnerAdminClient()
  );
  const [admission, setAdmission] = createSignal<OwnerAdmission>({
    state: 'loading',
  });
  const [csrf, setCsrf] = createSignal<string | undefined>(undefined);
  const [sudoExpiresAt, setSudoExpiresAt] = createSignal(0);
  const [allocationTarget, setAllocationTarget] = createSignal<{
    view: 'pool' | 'account';
    id: string;
  }>();
  const rememberSudo = (expiresAt?: string | null) => {
    const deadline = expiresAt ? Date.parse(expiresAt) : 0;
    setSudoExpiresAt(deadline > Date.now() ? deadline : 0);
  };
  createEffect(() => {
    const deadline = sudoExpiresAt();
    if (!deadline) return;
    const timeout = setTimeout(
      () => setSudoExpiresAt(0),
      Math.max(0, deadline - Date.now())
    );
    onCleanup(() => clearTimeout(timeout));
  });
  const [epoch, setEpoch] = createSignal(1);
  const [section, setSectionState] = createSignal<OwnerSection>(
    props.initialSection ?? 'overview'
  );
  const [interval, setInterval] = createSignal<'24h' | '7d' | '30d'>('7d');
  const [timezone] = createSignal(
    Intl.DateTimeFormat().resolvedOptions().timeZone ?? 'UTC'
  );
  const [freshness, setFreshness] = createSignal<string | undefined>(undefined);

  const controllers = new Set<AbortController>();
  const resetListeners = new Set<() => void>();

  const beginRequest = () => {
    const current = epoch();
    const controller = new AbortController();
    controllers.add(controller);
    return {
      epoch: current,
      context: { signal: controller.signal } satisfies OwnerRequestContext,
      finish: () => {
        controllers.delete(controller);
      },
      abort: () => {
        controller.abort();
      },
    };
  };

  const closeSession = () => {
    for (const controller of controllers) controller.abort();
    controllers.clear();
    setCsrf(undefined);
    setSudoExpiresAt(0);
    setAllocationTarget(undefined);
    setAdmission({ state: 'loading' });
    setEpoch((n) => n + 1);
    setFreshness(undefined);
    for (const listener of resetListeners) listener();
  };

  const registerReset = (listener: () => void) => {
    resetListeners.add(listener);
    return () => {
      resetListeners.delete(listener);
    };
  };

  // Server-side admission: the section renders only after /owner/session
  // confirms the deployment-bound owner. A denial closes the whole section.
  // The request setup is untracked: epoch bumps (section switch, session
  // close) must not refetch the session behind the gate.
  createEffect(() => {
    const fetcher = client();
    const request = untrack(() => beginRequest());
    fetcher
      .fetchSession(request.context)
      .then((session) => {
        if (request.context.signal.aborted || epoch() !== request.epoch) return;
        setCsrf(session.csrf_token);
        rememberSudo(session.sudo_expires_at);
        setAdmission({
          state: 'admitted',
          ownerAccountId: session.owner_account_id,
        });
      })
      .catch((error: unknown) => {
        if (request.context.signal.aborted || epoch() !== request.epoch) return;
        const described = describeOwnerError(error);
        setAdmission({
          state: 'denied',
          message: described.message,
          code: described.code,
        });
      })
      .finally(() => request.finish());
  });

  onCleanup(() => {
    for (const controller of controllers) controller.abort();
    controllers.clear();
    resetListeners.clear();
  });

  const setSection = (next: OwnerSection) => {
    if (next === section()) return;
    setSectionState(next);
    if (next !== 'allocations') setAllocationTarget(undefined);
    // Section switch bumps the epoch so a late response from the previous
    // section can never paint over the new one.
    setEpoch((n) => n + 1);
    setFreshness(undefined);
    for (const listener of resetListeners) listener();
  };

  const activateSudo = async () => {
    const api = client();
    const token = csrf();
    if (!token || !api.previewSudo || !api.activateSudo)
      throw new Error('Режим подтверждённых правок недоступен');
    const request = beginRequest();
    try {
      const preview = await api.previewSudo(request.context, token);
      if (request.context.signal.aborted) return;
      const assertion = await webauthnSign(preview);
      if (request.context.signal.aborted) return;
      if (!assertion)
        throw new Error('Ключ не подтвердил открытие режима правок');
      const active = await api.activateSudo(request.context, token, {
        preview_id: preview.preview_id,
        assertion,
      });
      if (!request.context.signal.aborted) rememberSudo(active.expires_at);
    } finally {
      request.finish();
    }
  };

  const value: OwnerAdminContextValue = {
    client,
    admission,
    csrf,
    sudoExpiresAt,
    activateSudo,
    allocationTarget,
    openAllocations: (view, id) => {
      setAllocationTarget({ view, id });
      setSection('allocations');
    },
    epoch,
    beginRequest,
    closeSession,
    section,
    setSection,
    interval,
    setInterval,
    timezone,
    freshness,
    setFreshness,
    registerReset,
  };

  return (
    <OwnerAdminContext.Provider value={value}>
      {props.children}
    </OwnerAdminContext.Provider>
  );
}

export function useOwnerAdmin(): OwnerAdminContextValue {
  const ctx = useContext(OwnerAdminContext);
  if (!ctx)
    throw new Error('useOwnerAdmin must be used within OwnerAdminProvider');
  return ctx;
}

// ---------------------------------------------------------------------------
// Generation-fenced query. Late responses from a previous epoch are dropped;
// switching the selected object aborts the previous fetch via the key change.
// ---------------------------------------------------------------------------

export type OwnerQueryResult<T> = {
  data: Accessor<T | undefined>;
  loading: Accessor<boolean>;
  error: Accessor<
    { message: string; code: string; retryable: boolean } | undefined
  >;
  refetch: () => void;
};

export function useOwnerQuery<T>(
  key: Accessor<string | undefined>,
  loader: (ctx: OwnerRequestContext) => Promise<T>,
  options: { enabled?: Accessor<boolean> } = {}
): OwnerQueryResult<T> {
  const owner = useOwnerAdmin();
  const [data, setData] = createSignal<T | undefined>(undefined);
  const [loading, setLoading] = createSignal(false);
  const [error, setError] = createSignal<
    { message: string; code: string; retryable: boolean } | undefined
  >(undefined);
  const [nonce, setNonce] = createSignal(0);
  // Guards late responses when the query key changes inside one epoch.
  let lastRun = 0;
  // The key whose data is currently on screen. A refetch of the same key
  // keeps the old data visible instead of flashing an empty state (and
  // unmounting mounted command runners).
  let loadedKey: string | undefined;

  const unregisterReset = owner.registerReset(() => {
    loadedKey = undefined;
    setData(undefined);
    setError(undefined);
    setLoading(true);
  });
  onCleanup(unregisterReset);

  createEffect(() => {
    const epochAtStart = owner.epoch();
    const myRun = ++lastRun;
    const queryKey = key();
    const enabled = options.enabled ? options.enabled() : true;
    void nonce();
    const admitted = owner.admission().state === 'admitted';
    if (!enabled || !admitted || queryKey === undefined) {
      loadedKey = undefined;
      setData(undefined);
      setError(undefined);
      setLoading(false);
      return;
    }
    if (loadedKey !== queryKey) {
      loadedKey = queryKey;
      setData(undefined);
    }
    setError(undefined);
    // Keep the current view on refetch without making loaded data a trigger
    // for another request.
    setLoading(untrack(data) === undefined);
    const request = owner.beginRequest();
    // Abandon the previous key's fetch: its late response must never paint
    // over the newly selected object.
    onCleanup(() => request.abort());
    loader(request.context)
      .then((result) => {
        if (
          request.context.signal.aborted ||
          owner.epoch() !== epochAtStart ||
          myRun !== lastRun
        ) {
          return;
        }
        setData(() => result);
        setError(undefined);
      })
      .catch((failure: unknown) => {
        if (
          request.context.signal.aborted ||
          owner.epoch() !== epochAtStart ||
          myRun !== lastRun
        ) {
          return;
        }
        setData(undefined);
        setError(describeOwnerError(failure));
      })
      .finally(() => {
        request.finish();
        if (owner.epoch() === epochAtStart && myRun === lastRun)
          setLoading(false);
      });
  });

  return {
    data,
    loading,
    error,
    refetch: () => setNonce((n) => n + 1),
  };
}

// ---------------------------------------------------------------------------
// Shared status primitives. Unknown source is never rendered as zero/inactive.
// ---------------------------------------------------------------------------

export function OwnerLoading(props: { label?: string }) {
  return (
    <div role="status" aria-live="polite" class="owner-status">
      {props.label ?? 'Загрузка…'}
    </div>
  );
}

export function OwnerErrorView(props: {
  error: { message: string; code: string; retryable: boolean };
  onRetry?: () => void;
}) {
  return (
    <div role="alert" class="owner-status owner-status-error">
      <div>{props.error.message}</div>
      <Show when={props.onRetry && props.error.retryable}>
        <button
          type="button"
          class="owner-btn"
          onClick={() => props.onRetry?.()}
        >
          Повторить безопасно
        </button>
      </Show>
    </div>
  );
}

export function OwnerEmpty(props: { label?: string }) {
  return <div class="owner-status">{props.label ?? 'Пусто: записей нет'}</div>;
}

/** A value the source did not provide. Renders a dash, never 0/inactive. */
export function OwnerUnknown(props: { note?: string; label?: string }) {
  return (
    <span
      class="owner-unknown"
      title={props.note ?? 'Источник не вернул значение — это не ноль'}
    >
      {props.label ?? '—'}
    </span>
  );
}

export function formatUnknown(value: unknown): JSX.Element {
  if (value === null || value === undefined) return <OwnerUnknown />;
  if (typeof value === 'number' && !Number.isFinite(value))
    return <OwnerUnknown />;
  return <>{String(value)}</>;
}

// ---------------------------------------------------------------------------
// Split list + object card with keyboard navigation and narrow-screen card.
// ---------------------------------------------------------------------------

export type ObjectSplitProps<T> = {
  items: T[];
  getKey: (item: T) => string;
  renderRow: (item: T, selected: boolean) => JSX.Element;
  renderCard: (item: T) => JSX.Element;
  selectedKey: string | undefined;
  onSelect: (key: string | undefined) => void;
  listLabel: string;
  emptyLabel?: string;
};

export function ObjectSplit<T>(props: ObjectSplitProps<T>) {
  const indexOf = (key: string | undefined) =>
    key === undefined
      ? -1
      : props.items.findIndex((item) => props.getKey(item) === key);

  const move = (delta: 1 | -1) => {
    if (props.items.length === 0) return;
    const current = indexOf(props.selectedKey);
    const next =
      current < 0
        ? delta === 1
          ? 0
          : props.items.length - 1
        : (current + delta + props.items.length) % props.items.length;
    props.onSelect(props.getKey(props.items[next]));
  };

  const onListKeyDown = (event: KeyboardEvent) => {
    if (event.key === 'ArrowDown' || event.key === 'ArrowRight') {
      event.preventDefault();
      move(1);
    } else if (event.key === 'ArrowUp' || event.key === 'ArrowLeft') {
      event.preventDefault();
      move(-1);
    } else if (event.key === 'Enter') {
      const focused = (event.target as HTMLElement | null)?.closest?.(
        '[data-row-key]'
      );
      const key = focused?.getAttribute('data-row-key') ?? undefined;
      if (key) {
        event.preventDefault();
        props.onSelect(key);
      }
    } else if (event.key === 'Escape') {
      props.onSelect(undefined);
    }
  };

  const selected = createMemo(() =>
    props.selectedKey === undefined
      ? undefined
      : props.items.find((item) => props.getKey(item) === props.selectedKey)
  );

  return (
    <div
      class={`owner-split ${props.selectedKey !== undefined ? 'owner-split-open' : ''}`}
      onKeyDown={onListKeyDown}
    >
      <div
        role="listbox"
        aria-label={props.listLabel}
        aria-activedescendant={props.selectedKey ?? undefined}
        tabindex={0}
        class="owner-list"
      >
        <Show
          when={props.items.length > 0}
          fallback={<OwnerEmpty label={props.emptyLabel} />}
        >
          <For each={props.items}>
            {(item) => {
              const key = props.getKey(item);
              const isSelected = () => props.selectedKey === key;
              return (
                <div
                  role="option"
                  id={`owner-row-${key}`}
                  data-row-key={key}
                  aria-selected={isSelected()}
                  tabindex={-1}
                  class={`owner-row ${isSelected() ? 'owner-row-selected' : ''}`}
                  onClick={() => props.onSelect(isSelected() ? undefined : key)}
                >
                  {props.renderRow(item, isSelected())}
                </div>
              );
            }}
          </For>
        </Show>
      </div>
      <Show when={selected()}>
        {(item) => (
          <div
            role="complementary"
            aria-label="Карточка объекта"
            class="owner-card"
          >
            <button
              type="button"
              class="owner-btn owner-back"
              onClick={() => props.onSelect(undefined)}
            >
              ← К списку
            </button>
            {props.renderCard(item())}
          </div>
        )}
      </Show>
    </div>
  );
}

// ---------------------------------------------------------------------------
// Command runner: preview effect -> explicit confirmation -> confirmed result.
// Refuses unsupported actions; never reports fake success.
// ---------------------------------------------------------------------------

export type CommandDraft = {
  label: string;
  command: OwnerCommand;
  supported: boolean;
  unsupportedReason?: string;
};

export type SignAssertion = (
  preview: OwnerPreview
) => Promise<OwnerAssertion | undefined>;

async function webauthnSign(
  preview: OwnerSudoPreview,
  signal?: AbortSignal
): Promise<OwnerAssertion | undefined> {
  const credentials = navigator?.credentials;
  if (!credentials || typeof credentials.get !== 'function') return undefined;
  const decode = (value: string) =>
    Uint8Array.from(atob(value.replace(/-/g, '+').replace(/_/g, '/')), (c) =>
      c.charCodeAt(0)
    );
  const challenge = decode(preview.challenge);
  const allowCredentials: PublicKeyCredentialDescriptor[] =
    preview.allow_credentials.map((id) => ({
      type: 'public-key',
      id: decode(id),
    }));
  const result = (await credentials.get({
    signal,
    publicKey: {
      challenge,
      rpId: preview.rp_id || undefined,
      allowCredentials,
      userVerification: 'required',
    },
  })) as PublicKeyCredential | null;
  if (!result) return undefined;
  const response = result.response as AuthenticatorAssertionResponse;
  const encode = (buffer: ArrayBuffer) =>
    btoa(String.fromCharCode(...new Uint8Array(buffer)))
      .replace(/\+/g, '-')
      .replace(/\//g, '_')
      .replace(/=+$/, '');
  return {
    credential_id: result.id,
    client_data_json: encode(response.clientDataJSON),
    authenticator_data: encode(response.authenticatorData),
    signature: encode(response.signature),
  };
}

export function CommandRunner(props: {
  draft: () => CommandDraft;
  sign?: SignAssertion;
  onApplied?: (receipt: OwnerReceipt) => void;
  compact?: boolean;
}) {
  const owner = useOwnerAdmin();
  const [phase, setPhase] = createSignal<
    | 'idle'
    | 'previewing'
    | 'preview'
    | 'executing'
    | 'done'
    | 'failed'
    | 'unsupported'
  >('idle');
  const [preview, setPreview] = createSignal<OwnerPreview | undefined>(
    undefined
  );
  const [receipt, setReceipt] = createSignal<OwnerReceipt | undefined>(
    undefined
  );
  const [failure, setFailure] = createSignal<
    { message: string; code: string; retryable: boolean } | undefined
  >(undefined);
  const [confirmed, setConfirmed] = createSignal(false);
  let submitted: OwnerCommand | undefined;
  let cycle = 0;

  const routine = (command: OwnerCommand) => {
    const action = command.action;
    return (
      action.kind === 'change' &&
      action.domain === 'allocations' &&
      ['set_allocation', 'grant_boost', 'set_ai_pause'].includes(
        String(action.input.action)
      )
    );
  };
  const usesSudo = (shown: OwnerPreview) =>
    shown.requires_assertion === false &&
    !!submitted &&
    routine(submitted) &&
    owner.sudoExpiresAt() > Date.now();

  const resetAfterObjectSwitch = () => {
    cycle += 1;
    submitted = undefined;
    setPhase('idle');
    setPreview(undefined);
    setReceipt(undefined);
    setFailure(undefined);
    setConfirmed(false);
  };
  onCleanup(owner.registerReset(resetAfterObjectSwitch));
  onCleanup(() => {
    cycle += 1;
  });

  // A changed draft invalidates any shown preview or result: the confirmed
  // effect is never silently extended by later edits. Track only the draft
  // (not phase), otherwise reaching 'done'/'failed' would reset itself.
  let lastDraftKey = '';
  createEffect(() => {
    const current = props.draft();
    // A refetch briefly clears the page data (draft becomes undefined) and
    // then restores the same command; neither may wipe the receipt of the
    // command that just completed. Only a meaningfully different draft resets.
    if (!current) return;
    const key = JSON.stringify([
      current.supported,
      current.command,
      current.unsupportedReason ?? null,
    ]);
    untrack(() => {
      if (key !== lastDraftKey) {
        lastDraftKey = key;
        if (phase() !== 'idle') resetAfterObjectSwitch();
      }
    });
  });

  const startPreview = () => {
    const current = props.draft();
    if (!current.supported) {
      setPhase('unsupported');
      return;
    }
    // One command_id per draft: retries replay the SAME command, so a lost
    // gateway can never double-apply.
    const command = submitted ?? {
      ...current.command,
      command_id: newCommandId(),
    };
    submitted = command;
    const currentCycle = ++cycle;
    setPhase('previewing');
    setFailure(undefined);
    const token = owner.csrf();
    if (!token) {
      setPhase('failed');
      setFailure({
        message: 'Нет допуска владельца',
        code: 'forbidden',
        retryable: false,
      });
      return;
    }
    const request = owner.beginRequest();
    owner
      .client()
      .previewCommand(request.context, token, command)
      .then((result) => {
        if (request.context.signal.aborted || currentCycle !== cycle) return;
        setPreview(result);
        setPhase('preview');
      })
      .catch((error: unknown) => {
        if (request.context.signal.aborted || currentCycle !== cycle) return;
        setPhase('failed');
        setFailure(describeOwnerError(error));
      })
      .finally(() => request.finish());
  };

  const execute = async () => {
    const shown = preview();
    const command = submitted;
    const token = owner.csrf();
    if (!shown || !command || !token || !confirmed() || phase() === 'executing')
      return;
    const currentCycle = cycle;
    const underSudo = usesSudo(shown);
    if (!underSudo && shown.requires_assertion === false && routine(command)) {
      // This preview was issued without a challenge during the window.
      setConfirmed(false);
      setPreview(undefined);
      startPreview();
      return;
    }
    setPhase('executing');
    setFailure(undefined);
    const request = owner.beginRequest();
    try {
      let assertion: OwnerAssertion | undefined;
      if (!underSudo) {
        try {
          assertion = await (props.sign
            ? props.sign(shown)
            : webauthnSign(shown, request.context.signal));
        } catch {
          assertion = undefined;
        }
        if (
          request.context.signal.aborted ||
          currentCycle !== cycle ||
          owner.epoch() !== request.epoch
        )
          return;
        if (!assertion) {
          setPhase('preview');
          setFailure({
            message:
              'Подтверждение ключом недоступно: команда не выполнена. Ничего не применено.',
            code: 'assertion_unavailable',
            retryable: false,
          });
          return;
        }
      }
      const result = await owner
        .client()
        .executeCommand(request.context, token, {
          command,
          preview_id: shown.preview_id,
          version: shown.version,
          ...(assertion ? { assertion } : {}),
        });
      if (
        request.context.signal.aborted ||
        currentCycle !== cycle ||
        owner.epoch() !== request.epoch
      )
        return;
      setReceipt(result);
      setPhase('done');
      props.onApplied?.(result);
    } catch (error: unknown) {
      if (
        request.context.signal.aborted ||
        currentCycle !== cycle ||
        owner.epoch() !== request.epoch
      )
        return;
      setPhase('failed');
      setFailure(describeOwnerError(error));
    } finally {
      request.finish();
    }
  };

  const retry = () => {
    // Retry replays the SAME command_id (already confirmed by the owner):
    // the server answers with the original receipt instead of applying twice.
    if (preview() && confirmed()) {
      fireAndForget(execute(), 'owner-admin');
      return;
    }
    startPreview();
  };

  const draft = createMemo(() => props.draft());

  return (
    <div
      class={`owner-command ${props.compact ? 'owner-command-compact' : ''}`}
    >
      <Show when={phase() === 'idle'}>
        <button
          type="button"
          class="owner-btn owner-btn-primary"
          disabled={!draft().supported}
          title={draft().supported ? undefined : draft().unsupportedReason}
          onClick={startPreview}
        >
          {draft().label}
        </button>
        <Show when={!draft().supported && draft().unsupportedReason}>
          <div class="owner-note">{draft().unsupportedReason}</div>
        </Show>
      </Show>
      <Show when={phase() === 'unsupported'}>
        <div role="alert" class="owner-status owner-status-error">
          Действие не поддерживается:{' '}
          {draft().unsupportedReason ?? 'нет исполнителя'}. Ничего не выполнено.
        </div>
      </Show>
      <Show when={phase() === 'previewing'}>
        <OwnerLoading label="Считаю предварительный эффект…" />
      </Show>
      <Show
        when={(phase() === 'preview' || phase() === 'executing') && preview()}
      >
        {(shown) => (
          <div class="owner-preview">
            <div class="owner-preview-title">Предварительный эффект</div>
            <dl class="owner-kv">
              <div>
                <dt>Было</dt>
                <dd>
                  <code>{JSON.stringify(shown().before)}</code>
                </dd>
              </div>
              <div>
                <dt>Станет</dt>
                <dd>
                  <code>{JSON.stringify(shown().after)}</code>
                </dd>
              </div>
              <div>
                <dt>Версия цели</dt>
                <dd>{String(shown().version)}</dd>
              </div>
              <div>
                <dt>Предпросмотр действует до</dt>
                <dd>{String(shown().expires_at)}</dd>
              </div>
            </dl>
            <label class="owner-confirm">
              <input
                type="checkbox"
                checked={confirmed()}
                disabled={phase() === 'executing'}
                // Idempotent boolean set: toggling delivers input, change, or
                // both depending on the environment; either one confirms.
                onInput={(event) => setConfirmed(event.currentTarget.checked)}
                onChange={(event) => setConfirmed(event.currentTarget.checked)}
              />
              Подтверждаю применение именно этого эффекта
            </label>
            <div class="owner-row-actions">
              <button
                type="button"
                class="owner-btn owner-btn-primary"
                disabled={!confirmed() || phase() === 'executing'}
                onClick={() => fireAndForget(execute(), 'owner-admin')}
              >
                {phase() === 'executing'
                  ? 'Применяю…'
                  : usesSudo(shown())
                    ? 'Применить в режиме подтверждённых правок'
                    : 'Применить с ключом'}
              </button>
              <button
                type="button"
                class="owner-btn"
                disabled={phase() === 'executing'}
                onClick={resetAfterObjectSwitch}
              >
                Отменить
              </button>
            </div>
            <Show when={failure()}>
              {(problem) => (
                <div role="alert" class="owner-status owner-status-error">
                  {problem().message}
                </div>
              )}
            </Show>
          </div>
        )}
      </Show>
      <Show when={phase() === 'done' && receipt()}>
        {(confirmedReceipt) => (
          <div role="status" class="owner-status owner-status-ok">
            Применено: команда <code>{confirmedReceipt().command_id}</code>,
            поколение {confirmedReceipt().generation}
            <Show when={confirmedReceipt().result !== undefined}>
              {' '}
              · результат{' '}
              <code>{JSON.stringify(confirmedReceipt().result)}</code>
            </Show>
          </div>
        )}
      </Show>
      <Show when={phase() === 'failed' && failure()}>
        {(problem) => (
          <div role="alert" class="owner-status owner-status-error">
            <div>{problem().message}</div>
            <Show when={problem().retryable}>
              <button type="button" class="owner-btn" onClick={retry}>
                Повторить безопасно (тот же идентификатор команды)
              </button>
            </Show>
            <button
              type="button"
              class="owner-btn"
              onClick={resetAfterObjectSwitch}
            >
              Начать заново
            </button>
          </div>
        )}
      </Show>
    </div>
  );
}

// ---------------------------------------------------------------------------
// Shell: top bar (search + interval/timezone/freshness), left nav, sections.
// ---------------------------------------------------------------------------

function TopBar(props: { search: string; onSearch: (query: string) => void }) {
  const owner = useOwnerAdmin();
  let searchRef: HTMLInputElement | undefined;
  return (
    <header class="owner-topbar">
      <div class="owner-brand">Владелец · Rox</div>
      <input
        ref={searchRef}
        type="search"
        role="searchbox"
        aria-label="Поиск по разделу"
        placeholder="Поиск по разделу…"
        class="owner-search"
        value={props.search}
        disabled={
          ![
            'allocations',
            'supply',
            'people',
            'companies',
            'teams',
            'spaces',
            'keys',
          ].includes(owner.section())
        }
        onInput={(event) => props.onSearch(event.currentTarget.value)}
        onKeyDown={(event) => {
          if (event.key === '/') {
            event.preventDefault();
            searchRef?.focus();
          }
        }}
      />
      <label class="owner-interval">
        Период
        <select
          aria-label="Интервал"
          value={owner.interval()}
          onChange={(event) =>
            owner.setInterval(event.currentTarget.value as '24h' | '7d' | '30d')
          }
        >
          <option value="24h">24 ч</option>
          <option value="7d">7 дн</option>
          <option value="30d">30 дн</option>
        </select>
      </label>
      <span class="owner-tz" title="Часовой пояс отображения">
        {owner.timezone()}
      </span>
      <span class="owner-freshness" aria-live="polite" title="Свежесть данных">
        {owner.freshness() ?? 'свежесть неизвестна'}
      </span>
      <Show
        when={
          owner.admission().state === 'admitted' &&
          owner.client().previewSudo &&
          owner.client().activateSudo
        }
      >
        <SudoControl />
      </Show>
      <button
        type="button"
        class="owner-btn"
        onClick={() => owner.closeSession()}
      >
        Закрыть сессию
      </button>
    </header>
  );
}

function SudoControl() {
  const owner = useOwnerAdmin();
  const [busy, setBusy] = createSignal(false);
  const [failure, setFailure] = createSignal<string>();
  const activate = async () => {
    setBusy(true);
    setFailure(undefined);
    try {
      await owner.activateSudo();
    } catch (error) {
      setFailure(describeOwnerError(error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <>
      <Show
        when={owner.sudoExpiresAt()}
        fallback={
          <Button
            type="button"
            size="sm"
            variant="secondary"
            disabled={busy()}
            title="Открывает 15 минут правок лимитов, пауз и временных прибавок. Остальные команды по-прежнему требуют ключ."
            onClick={() => fireAndForget(activate(), 'owner-admin')}
          >
            {busy() ? 'Подтверждаю ключом…' : 'Разрешить правки на 15 мин'}
          </Button>
        }
      >
        {(deadline) => (
          <span
            class="owner-badge owner-badge-ok"
            role="status"
            title="Предпросмотр и подтверждение остаются обязательными. Изменения политик, ключей и пулов требуют отдельной подписи."
          >
            Правки до{' '}
            <time dateTime={new Date(deadline()).toISOString()}>
              {new Date(deadline()).toLocaleTimeString('ru-RU', {
                hour: '2-digit',
                minute: '2-digit',
                timeZone: owner.timezone(),
              })}
            </time>
          </span>
        )}
      </Show>
      <Show when={failure()}>
        <span role="alert" class="owner-note">
          {failure()}
        </span>
      </Show>
    </>
  );
}

export function OwnerAdminRoot() {
  const owner = useOwnerAdmin();
  const [search, setSearch] = createSignal('');
  const group = createMemo(() => {
    const current = owner.section();
    return (
      OWNER_NAVIGATION.find(({ sections }) => sections.includes(current)) ??
      OWNER_NAVIGATION[0]
    );
  });
  createEffect(() => {
    void owner.section();
    setSearch('');
  });
  const denied = createMemo(() => {
    const admission = owner.admission();
    return admission.state === 'denied' ? admission : undefined;
  });

  return (
    <div class="owner-admin">
      <style>{OWNER_CSS}</style>
      <TopBar search={search()} onSearch={setSearch} />
      <div class="owner-body">
        <nav aria-label="Разделы владельца" class="owner-nav" role="tablist">
          <For each={OWNER_NAVIGATION}>
            {(item, index) => (
              <button
                type="button"
                role="tab"
                id={`owner-tab-${item.sections[0]}`}
                aria-controls="owner-current-panel"
                aria-selected={group() === item}
                tabIndex={group() === item ? 0 : -1}
                class="owner-nav-item"
                classList={{ 'owner-nav-active': group() === item }}
                onClick={() => {
                  if (group() !== item) owner.setSection(item.sections[0]);
                }}
                onKeyDown={(event) => {
                  const length = OWNER_NAVIGATION.length;
                  let next: number;
                  switch (event.key) {
                    case 'Home':
                      next = 0;
                      break;
                    case 'End':
                      next = length - 1;
                      break;
                    case 'ArrowDown':
                    case 'ArrowRight':
                      next = (index() + 1) % length;
                      break;
                    case 'ArrowUp':
                    case 'ArrowLeft':
                      next = (index() + length - 1) % length;
                      break;
                    default:
                      return;
                  }
                  event.preventDefault();
                  const destination = OWNER_NAVIGATION[next];
                  if (!destination) return;
                  const section = destination.sections[0];
                  if (destination !== item) owner.setSection(section);
                  event.currentTarget.parentElement
                    ?.querySelector<HTMLButtonElement>(`#owner-tab-${section}`)
                    ?.focus();
                }}
              >
                {item.label}
              </button>
            )}
          </For>
        </nav>
        <main
          class="owner-main"
          role="tabpanel"
          id="owner-current-panel"
          aria-labelledby={`owner-tab-${group().sections[0]}`}
        >
          <Show
            when={owner.admission().state === 'admitted'}
            fallback={
              <Switch>
                <Match when={owner.admission().state === 'loading'}>
                  <OwnerLoading label="Проверяю допуск владельца…" />
                </Match>
                <Match when={denied()}>
                  {(problem) => (
                    <div role="alert" class="owner-status owner-status-error">
                      Раздел владельца закрыт: {problem().message}
                    </div>
                  )}
                </Match>
              </Switch>
            }
          >
            <Show when={group().sections.length > 1}>
              <nav aria-label={group().label} class="owner-subnav">
                <For each={group().sections}>
                  {(name) => (
                    <button
                      type="button"
                      class="owner-nav-item"
                      classList={{
                        'owner-nav-active': owner.section() === name,
                      }}
                      aria-current={
                        owner.section() === name ? 'true' : undefined
                      }
                      onClick={() => owner.setSection(name)}
                    >
                      {SECTION_LABELS[name]}
                    </button>
                  )}
                </For>
              </nav>
            </Show>
            <Switch>
              <Match when={owner.section() === 'overview'}>
                <OwnerOverview />
              </Match>
              <Match when={owner.section() === 'supply'}>
                <SupplyPools search={search()} />
              </Match>
              <Match when={owner.section() === 'allocations'}>
                <AllocationsMatrix
                  search={search()}
                  initial={owner.allocationTarget()}
                />
              </Match>
              <Match when={owner.section() === 'team_limits'}>
                <TeamLimits search={search()} />
              </Match>
              <Match when={owner.section() === 'admins'}>
                <Admins />
              </Match>
              <Match
                when={
                  owner.section() === 'people' ||
                  owner.section() === 'companies'
                }
              >
                <Directory
                  search={search()}
                  initialTab={
                    owner.section() === 'companies' ? 'companies' : 'people'
                  }
                />
              </Match>
              <Match
                when={
                  owner.section() === 'teams' || owner.section() === 'spaces'
                }
              >
                <Directory
                  search={search()}
                  initialTab="teams"
                  spaces={owner.section() === 'spaces'}
                />
              </Match>
              <Match when={owner.section() === 'keys'}>
                <Keys search={search()} />
              </Match>
              <Match when={owner.section() === 'rules'}>
                <Limits />
              </Match>
              <Match when={owner.section() === 'feed'}>
                <FeedCms search={search()} />
              </Match>
              <Match when={owner.section() === 'spend'}>
                <Usage search={search()} />
              </Match>
              <Match when={owner.section() === 'capacity'}>
                <Capacity />
              </Match>
              <Match when={owner.section() === 'services'}>
                <Services search={search()} />
              </Match>
              <Match when={owner.section() === 'audit'}>
                <Audit />
              </Match>
              <Match when={owner.section() === 'grafana'}>
                <Monitoring />
              </Match>
            </Switch>
          </Show>
        </main>
      </div>
    </div>
  );
}

/** Route entry: gated owner console. Only the section slug travels in the URL. */
export function OwnerAdminRouteView() {
  const params = useParams<{ section?: string }>();
  const initial = isOwnerSection(params.section) ? params.section : 'overview';
  return (
    <OwnerAdminProvider initialSection={initial}>
      <OwnerAdminRoot />
    </OwnerAdminProvider>
  );
}

const OWNER_CSS = `
.owner-admin { font-family: -apple-system, BlinkMacSystemFont, 'Inter', 'SF Pro Text', system-ui, sans-serif; font-size: 13px; line-height: 1.48; color: #0f172a; background: #f8fafc; min-height: 100%; }
.owner-admin code { font-family: 'Rox Mono', ui-monospace, SFMono-Regular, Menlo, monospace; }
.owner-topbar { display: flex; gap: 10px; align-items: center; padding: 10px 16px; border-bottom: 1px solid #e2e8f0; background: #fff; position: sticky; top: 0; z-index: 5; flex-wrap: wrap; }
.owner-brand { font-weight: 700; letter-spacing: -0.01em; color: #0f172a; margin-right: 8px; }
.owner-search { flex: 1 1 180px; min-width: 140px; padding: 6px 10px; border: 1px solid #cbd5e1; border-radius: 6px; font: inherit; background: #f8fafc; }
.owner-search:focus { background: #fff; }
.owner-interval { display: flex; gap: 6px; align-items: center; color: #475569; }
.owner-interval select { font: inherit; padding: 5px 8px; border: 1px solid #cbd5e1; border-radius: 6px; background: #fff; }
.owner-tz, .owner-freshness { color: #64748b; white-space: nowrap; font-size: 12px; }
.owner-body { display: flex; min-height: calc(100vh - 52px); }
.owner-nav { display: flex; flex-direction: column; gap: 3px; padding: 12px 10px; border-right: 1px solid #e2e8f0; min-width: 196px; background: #fff; }
.owner-nav-item { text-align: left; padding: 7px 11px; border: 1px solid transparent; border-radius: 7px; background: none; font: inherit; color: #334155; cursor: pointer; }
.owner-nav-item:hover { background: #f1f5f9; color: #0f172a; }
.owner-admin :is(button, input, select, textarea, summary, [tabindex]):focus-visible { outline: 2px solid var(--color-accent, #2563eb); outline-offset: 2px; }
.owner-nav-active { background: #eff6ff; border-color: #bfdbfe; color: #1d4ed8; font-weight: 600; }
.owner-main { flex: 1; padding: 18px 20px; min-width: 0; max-width: 1440px; }
.owner-subnav { display: flex; flex-wrap: wrap; gap: 4px; padding-block-end: 9px; margin-block-end: 12px; border-bottom: 1px solid var(--owner-edge); }
.owner-section h2 { font-size: 17px; font-weight: 700; letter-spacing: -0.015em; margin: 0 0 10px; color: #0f172a; }
.owner-section h3 { font-size: 14px; font-weight: 600; margin: 14px 0 8px; color: #1e293b; }
.owner-split { display: flex; gap: 14px; align-items: flex-start; }
.owner-list { flex: 1 1 38%; min-width: 240px; display: flex; flex-direction: column; gap: 6px; max-height: 72vh; overflow: auto; }
.owner-card { flex: 1 1 62%; min-width: 0; border: 1px solid #e2e8f0; border-radius: 10px; padding: 14px 16px; background: #fff; box-shadow: 0 1px 2px rgba(15, 23, 42, 0.04); }
.owner-row { border: 1px solid #e2e8f0; border-radius: 8px; padding: 9px 11px; background: #fff; cursor: pointer; }
.owner-row:hover { background: #f8fafc; border-color: #cbd5e1; }
.owner-row-selected { border-color: #2563eb; background: #eff6ff; }
.owner-kv { display: grid; gap: 6px; margin: 0 0 10px; }
.owner-kv > div { display: grid; grid-template-columns: 180px 1fr; gap: 8px; }
.owner-kv dt { color: #64748b; }
.owner-kv dd { margin: 0; overflow-wrap: anywhere; }
.owner-kv code { font-size: 12px; background: #f1f5f9; padding: 1px 5px; border-radius: 4px; }
.owner-status { padding: 10px 12px; border: 1px solid #e2e8f0; border-radius: 8px; background: #fff; }
.owner-status-error { border-color: #fca5a5; background: #fef2f2; color: #991b1b; }
.owner-status-ok { border-color: #86efac; background: #f0fdf4; color: #166534; }
.owner-unknown { color: #94a3b8; border-bottom: 1px dotted #94a3b8; }
.owner-note { color: #64748b; font-size: 12px; }
.owner-btn { font: inherit; font-weight: 500; padding: 6px 12px; border: 1px solid #cbd5e1; border-radius: 7px; background: #fff; color: #1e293b; cursor: pointer; }
.owner-btn:hover:not(:disabled) { background: #f1f5f9; }
.owner-btn:disabled { opacity: 0.45; cursor: not-allowed; }
.owner-btn-primary { background: #1d4ed8; border-color: #1d4ed8; color: #fff; }
.owner-btn-primary:hover:not(:disabled) { background: #1e40af; }
.owner-back { display: none; margin-bottom: 8px; }
.owner-row-actions { display: flex; gap: 8px; margin-top: 10px; flex-wrap: wrap; }
.owner-preview { border: 1px solid #bfdbfe; background: #eff6ff; border-radius: 8px; padding: 10px 12px; margin-top: 10px; }
.owner-preview-title { font-weight: 600; margin-bottom: 6px; color: #1e3a8a; }
.owner-confirm { display: flex; gap: 8px; align-items: flex-start; margin-top: 10px; }
.owner-command { margin-top: 12px; }
.owner-form { display: grid; gap: 10px; margin: 10px 0; }
.owner-form label { display: grid; gap: 4px; color: #334155; font-size: 12px; font-weight: 500; }
.owner-form input, .owner-form select, .owner-form textarea { font: inherit; font-weight: 400; padding: 6px 9px; border: 1px solid #cbd5e1; border-radius: 6px; background: #fff; color: #0f172a; }
.owner-table { border-collapse: collapse; width: 100%; font-size: 12px; background: #fff; border-radius: 8px; overflow: hidden; }
.owner-table th, .owner-table td { border: 1px solid #e2e8f0; padding: 7px 9px; text-align: left; vertical-align: top; }
.owner-table th { background: #f8fafc; font-weight: 600; color: #334155; }
.owner-card-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 8px; flex-wrap: wrap; margin-bottom: 10px; }
.owner-card-head h3 { margin: 0; font-size: 14px; }
.owner-card-free { border-color: #0f766e; background: #f0fdfa; }
.owner-pool-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 12px; margin: 10px 0 16px; }
.owner-form-grid { grid-template-columns: repeat(auto-fit, minmax(210px, 1fr)); }
.owner-app-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(145px, 1fr)); gap: 6px; margin-top: 8px; }
.owner-app-chip { display: flex !important; flex-direction: row; align-items: center; gap: 6px; padding: 6px 9px; border: 1px solid #cbd5e1; border-radius: 7px; background: #f8fafc; cursor: pointer; font-weight: 500; color: #1e293b; }
.owner-app-chip:hover { background: #eff6ff; border-color: #93c5fd; }
.owner-badge { display: inline-flex; align-items: center; padding: 2px 8px; border-radius: 999px; font-size: 11px; font-weight: 600; white-space: nowrap; }
.owner-badge-ok { background: #dcfce7; color: #166534; }
.owner-badge-warn { background: #fef3c7; color: #92400e; }
.owner-badge-danger { background: #fee2e2; color: #991b1b; }
.owner-badge-free { background: #ccfbf1; color: #0f766e; }
.owner-admin { --owner-surface: var(--color-surface, #fff); --owner-base: var(--color-surface-2, #f8fafc); --owner-ink: var(--color-ink, #0f172a); --owner-muted: var(--color-ink-muted, #475569); --owner-edge: var(--color-edge, #cbd5e1); --owner-accent: var(--color-accent, #1d4ed8); color: var(--owner-ink); background: var(--owner-base); }
.owner-admin :is(.owner-topbar, .owner-nav, .owner-card, .owner-status:not(.owner-status-error, .owner-status-ok), .owner-row, .owner-form input, .owner-form select, .owner-form textarea, .owner-interval select, .owner-table, .owner-limit-input, .owner-btn:not(.owner-btn-primary)) { background: var(--owner-surface); color: var(--owner-ink); border-color: var(--owner-edge); }
.owner-admin :is(.owner-preview, .owner-table th, .owner-kv code, .owner-search, .owner-app-chip) { color: var(--owner-ink); background: var(--owner-base); border-color: var(--owner-edge); }
.owner-admin :is(.owner-brand, .owner-section h2, .owner-section h3, .owner-preview-title, .owner-nav-item) { color: var(--owner-ink); }
.owner-admin :is(.owner-note, .owner-kv dt, .owner-interval, .owner-tz, .owner-freshness, .owner-form label) { color: var(--owner-muted); }
.owner-admin :is(.owner-nav-item:hover, .owner-nav-active, .owner-btn:not(.owner-btn-primary):hover:not(:disabled), .owner-row:hover, .owner-row-selected, .owner-app-chip:hover) { background: color-mix(in srgb, var(--owner-accent) 12%, var(--owner-surface)); color: var(--owner-ink); }
.owner-admin :is(.owner-card, .owner-table) { box-shadow: none; }
.owner-admin .owner-table :is(th, td) { border: 0; border-bottom: 1px solid var(--owner-edge); overflow-wrap: anywhere; }
.owner-admin .owner-table td { border-color: var(--owner-edge); }
.owner-admin .owner-card-free { border-inline-start: 3px solid #0d9488; }
.owner-admin .owner-card-head { align-items: baseline; }
.owner-admin :is(.owner-section, .owner-card) p { margin: 0; }
.owner-stack { display: grid; min-width: 0; gap: 12px; }
.owner-actions-inline { margin-top: 0; align-items: center; }
.owner-table-scroll { max-width: 100%; overflow: auto; }
.owner-limit-input { width: 7.5em; min-width: 0; font: inherit; border: 1px solid var(--owner-edge, #cbd5e1); border-radius: 6px; padding: 5px 7px; }
.owner-form .owner-inline-check { display: flex; gap: 6px; align-items: center; }
.owner-form :is(input, select, textarea), .owner-form label { min-width: 0; }
.owner-form-grid { grid-template-columns: repeat(auto-fit, minmax(min(210px, 100%), 1fr)); }
.owner-pool-grid { grid-template-columns: repeat(auto-fit, minmax(min(270px, 100%), 1fr)); }
.owner-fieldset { min-width: 0; padding: 8px 12px; border: 1px solid var(--owner-edge, #cbd5e1); border-radius: 6px; }
.owner-editor-list { list-style: none; margin: 0; padding: 0; }
.owner-editor-list li { display: flex; justify-content: space-between; align-items: baseline; gap: 10px; flex-wrap: wrap; padding: 8px; border-bottom: 1px solid var(--owner-edge, #cbd5e1); }
.owner-metrics { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(180px, 100%), 1fr)); gap: 10px 20px; padding-block: 12px; margin: 0; border-block: 1px solid var(--owner-edge); }
.owner-metrics dt, .owner-metrics small { font-size: 12px; color: var(--owner-muted); }
.owner-metrics dd { font-family: 'Rox Mono', ui-monospace, monospace; font-size: 23px; margin: 0; }
.owner-overview-pool { display: grid; align-content: start; gap: 8px; }
.owner-pool-reading strong { display: block; font-family: 'Rox Mono', ui-monospace, monospace; font-size: 19px; }
.owner-pool-reading span { color: var(--owner-muted); }
.owner-pool-meter { width: 100%; height: 12px; accent-color: var(--owner-accent); }
.owner-pool-meter::-webkit-meter-bar { background: var(--owner-base); border-color: var(--owner-edge); }
.owner-pool-meter::-webkit-meter-optimum-value { background: var(--owner-accent); }
.owner-pool-foot { display: flex; flex-wrap: wrap; gap: 5px 12px; align-items: baseline; }
@media (max-width: 760px) {
  .owner-split-open .owner-list { display: none; }
  .owner-split .owner-card { flex-basis: 100%; }
  .owner-split-open .owner-back { display: inline-block; }
  .owner-nav { flex-direction: row; overflow-x: auto; min-width: 0; border-right: none; border-bottom: 1px solid #e2e8f0; }
  .owner-body { flex-direction: column; }
  .owner-main { padding: 12px; }
  .owner-nav-item { white-space: nowrap; }
  .owner-kv > div { grid-template-columns: minmax(90px, 40%) minmax(0, 1fr); }
}
@media (prefers-reduced-motion: reduce) {
  .owner-admin * { transition: none !important; animation: none !important; }
}
@media screen and (prefers-reduced-motion: no-preference) {
  .owner-row, .owner-btn, .owner-app-chip { transition: background-color 120ms ease, border-color 120ms ease; }
}
`;
