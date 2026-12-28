import { useNavigate, useParams } from '@app/lib/split-router';
import { fireAndForget } from '@core/util/fireAndForget';
import { lazy } from '@core/util/lazy';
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
  on,
  onCleanup,
  type ParentProps,
  Show,
  Suspense,
  Switch,
  untrack,
  useContext,
} from 'solid-js';
import { Admins } from './Admins';
import { AllocationsMatrix } from './AllocationsMatrix';
import { Audit } from './Audit';
import { BusinessOverview } from './BusinessOverview';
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
import { Plans } from './Plans';
import { OwnerDiff, OwnerTime } from './present';
import { Services } from './Services';
import { SupplyPools } from './SupplyPools';
import { TeamLimits } from './TeamLimits';
import { Usage } from './Usage';
import './owner-admin.css';
import { OwnerSelect } from './OwnerSelect';

// ---------------------------------------------------------------------------
// Sections. Only the section slug travels in the route; object selection uses
// opaque in-memory keys and never touches the URL (no personal data in URL).
// ---------------------------------------------------------------------------

// Loaded on demand: it brings the Home editor and the plugin list along.
const Defaults = lazy(async () => ({
  default: (await import('./Defaults')).Defaults,
}));

export const OWNER_SECTIONS = [
  'overview',
  'supply',
  'plans',
  'allocations',
  'team_limits',
  'defaults',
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
  plans: 'Тарифы',
  allocations: 'Лимиты моделей',
  team_limits: 'Лимиты команд',
  defaults: 'Настройки по умолчанию',
  admins: 'Доступ в эту панель',
  people: 'Люди',
  companies: 'Компании',
  teams: 'Команды',
  spaces: 'Пространства',
  keys: 'Ключи API',
  rules: 'Правила доступа',
  feed: 'Новостная лента',
  spend: 'Расход',
  capacity: 'Мощность',
  services: 'Состояние сервисов',
  audit: 'Журнал',
  grafana: 'Сервер и Grafana',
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
  { label: 'Люди и доступ', sections: ['people', 'keys', 'admins'] },
  { label: 'Команды и компании', sections: ['teams', 'companies', 'spaces'] },
  { label: SECTION_LABELS.feed, sections: ['feed'] },
  {
    label: 'Тарифы и лимиты',
    sections: ['plans', 'allocations', 'team_limits', 'rules'],
  },
  { label: SECTION_LABELS.defaults, sections: ['defaults'] },
  { label: 'Модели и расход', sections: ['supply', 'spend', 'capacity'] },
  { label: 'Мониторинг', sections: ['services', 'grafana'] },
  { label: SECTION_LABELS.audit, sections: ['audit'] },
];

/** Sections drawn by the directory: lists of people, teams and companies. */
const DIRECTORY_SECTIONS = ['people', 'companies', 'teams', 'spaces'] as const;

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
  /** The one person the people section shows, or everyone when unset. */
  personTarget: Accessor<string | undefined>;
  openPerson: (accountId: string) => void;
  showEveryone: () => void;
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
  /** Shows ids and source values next to their readable form. */
  showSource: Accessor<boolean>;
  setShowSource: (next: boolean) => void;
  freshness: Accessor<string | undefined>;
  setFreshness: (next: string | undefined) => void;
  /** Register a cleanup hook invoked synchronously on session/section switch. */
  registerReset: (listener: () => void) => () => void;
};

const OwnerAdminContext = createContext<OwnerAdminContextValue>();

export type OwnerAdminProviderProps = ParentProps<{
  client?: OwnerAdminClient;
  initialSection?: OwnerSection;
  onSectionChange?: (next: OwnerSection) => void;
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
  const [personTarget, setPersonTarget] = createSignal<string>();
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
  const [showSource, setShowSource] = createSignal(false);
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
    setPersonTarget(undefined);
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
    props.onSectionChange?.(next);
    if (next !== 'allocations') setAllocationTarget(undefined);
    if (next !== 'people') setPersonTarget(undefined);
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
    personTarget,
    openPerson: (accountId) => {
      setPersonTarget(accountId);
      setSection('people');
    },
    showEveryone: () => setPersonTarget(undefined),
    epoch,
    beginRequest,
    closeSession,
    section,
    setSection,
    interval,
    setInterval,
    timezone,
    showSource,
    setShowSource,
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
    // A control in the card has used the key, such as a list of options.
    if (event.defaultPrevented) return;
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
            <OwnerDiff before={shown().before} after={shown().after} />
            <p class="owner-note">
              Подтвердить нужно до <OwnerTime value={shown().expires_at} />.
              Потом предпросмотр придётся открыть заново.
            </p>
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
              Подтверждаю именно эти изменения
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
            Применено и записано в журнал.
            <details>
              <summary>Номер команды и ответ сервера</summary>
              <code>{confirmedReceipt().command_id}</code>, поколение{' '}
              {confirmedReceipt().generation}
              <Show when={confirmedReceipt().result !== undefined}>
                <div>
                  <code>{JSON.stringify(confirmedReceipt().result)}</code>
                </div>
              </Show>
            </details>
          </div>
        )}
      </Show>
      <Show when={phase() === 'failed' && failure()}>
        {(problem) => (
          <div role="alert" class="owner-status owner-status-error">
            <div>{problem().message}</div>
            <Show when={problem().retryable}>
              <button type="button" class="owner-btn" onClick={retry}>
                Повторить безопасно: изменение не применится дважды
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

const SEARCHABLE: readonly OwnerSection[] = [
  'allocations',
  'supply',
  'people',
  'companies',
  'teams',
  'spaces',
  'keys',
  'services',
  'feed',
];

/** Sections that count over the shared period. The others say their own. */
const WITH_PERIOD: readonly OwnerSection[] = ['overview', 'spend'];

function TopBar(props: { search: string; onSearch: (query: string) => void }) {
  const owner = useOwnerAdmin();
  return (
    <header class="owner-topbar">
      <div class="owner-brand">Панель владельца</div>
      <Show when={SEARCHABLE.includes(owner.section())}>
        <input
          type="search"
          role="searchbox"
          aria-label="Поиск по разделу"
          placeholder="Поиск по разделу…"
          class="owner-search"
          value={props.search}
          onInput={(event) => props.onSearch(event.currentTarget.value)}
        />
      </Show>
      <Show when={WITH_PERIOD.includes(owner.section())}>
        <OwnerSelect<'24h' | '7d' | '30d'>
          inline
          label="Период"
          name="Интервал"
          options={[
            { value: '24h', label: '24 часа' },
            { value: '7d', label: '7 дней' },
            { value: '30d', label: '30 дней' },
          ]}
          value={owner.interval()}
          onChange={(next) => owner.setInterval(next)}
        />
      </Show>
      <div class="owner-topbar-end">
        <Show when={owner.freshness()}>
          {(note) => (
            <span class="owner-tz" aria-live="polite">
              {note()}
            </span>
          )}
        </Show>
        <span class="owner-tz" title="В этом поясе показаны все даты">
          Время: {owner.timezone()}
        </span>
        <label
          class="owner-inline-check owner-tz"
          title="Рядом с именами и датами появятся ID и значения из базы"
        >
          <input
            type="checkbox"
            checked={owner.showSource()}
            onChange={(event) =>
              owner.setShowSource(event.currentTarget.checked)
            }
          />
          ID и исходные значения
        </label>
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
          title="Стирает загруженные данные и отменяет разрешение на правки"
          onClick={() => owner.closeSession()}
        >
          Закрыть сессию
        </button>
      </div>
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
  // On a phone the tabs are one scrolling row, so the open one may be outside.
  const keepInView = (tab: HTMLElement, isOpen: () => boolean) =>
    createEffect(
      on(isOpen, (open) => {
        if (open)
          requestAnimationFrame(() =>
            tab.scrollIntoView?.({ block: 'nearest', inline: 'center' })
          );
      })
    );
  const directorySection = () =>
    DIRECTORY_SECTIONS.find((name) => name === owner.section());
  const denied = createMemo(() => {
    const admission = owner.admission();
    return admission.state === 'denied' ? admission : undefined;
  });

  return (
    <div class="owner-admin">
      <TopBar search={search()} onSearch={setSearch} />
      <div class="owner-body">
        <nav aria-label="Разделы владельца" class="owner-nav" role="tablist">
          <For each={OWNER_NAVIGATION}>
            {(item, index) => (
              <button
                ref={(tab) => keepInView(tab, () => group() === item)}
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
                <div class="owner-stack">
                  <BusinessOverview />
                  <OwnerOverview />
                </div>
              </Match>
              <Match when={owner.section() === 'supply'}>
                <SupplyPools search={search()} />
              </Match>
              <Match when={owner.section() === 'plans'}>
                <Plans />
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
              <Match when={owner.section() === 'defaults'}>
                <Suspense fallback={<OwnerLoading />}>
                  <Defaults />
                </Suspense>
              </Match>
              <Match when={owner.section() === 'admins'}>
                <Admins />
              </Match>
              <Match when={directorySection()}>
                {(name) => <Directory search={search()} section={name()} />}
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

/** Follows Back and Forward: the address changed without a click here. */
function SectionFromAddress(props: { section: string | undefined }) {
  const owner = useOwnerAdmin();
  createEffect(
    on(
      () => props.section,
      (next) => owner.setSection(isOwnerSection(next) ? next : 'overview'),
      { defer: true }
    )
  );
  return null;
}

/** Route entry: gated owner console. Only the section slug travels in the URL. */
export function OwnerAdminRouteView() {
  const params = useParams<{ section?: string }>();
  const navigate = useNavigate();
  const initial = isOwnerSection(params.section) ? params.section : 'overview';
  return (
    <OwnerAdminProvider
      initialSection={initial}
      onSectionChange={(section) => {
        if (section === (params.section ?? 'overview')) return;
        fireAndForget(navigate(`/owner/${section}`), 'owner-admin');
      }}
    >
      <SectionFromAddress section={params.section} />
      <OwnerAdminRoot />
    </OwnerAdminProvider>
  );
}
