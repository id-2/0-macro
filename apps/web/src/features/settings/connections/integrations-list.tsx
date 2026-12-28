import { t } from '@app/lib/i18n';
import RoxLogo from '@icon/rox-logo.svg';
import PlugIcon from '@icon/system/regular/plug.svg';
import type { ConnectorSource } from '@queries/connectors';
import { Badge, cn } from '@ui';
import { Spinner } from '@ui/components/Spinner';
import { type Component, createSignal, For, type JSX, Show } from 'solid-js';
import { match } from 'ts-pattern';
import { settingsTarget } from '../core/settings-target';
import { type ConnectionState, StatusDot } from '../integration-ui';
import type { ConnectionFact } from './connection-facts';
import {
  type ConnectionSource,
  SourceBadge,
  SourceNotice,
  type SourceSubject,
} from './connection-source';
import { IntegrationDetailsDialog } from './integration-details';

/**
 * Whether an integration is in use; connected rows sort to the top. `checking`
 * and `unknown` are not `available`: until the answer is known, a row neither
 * says "not connected" nor offers to connect.
 */
export type IntegrationStatus =
  | ConnectionState
  | 'available'
  | 'checking'
  | 'unknown'
  /** Instructions with no connection to report. */
  | 'setup';

/**
 * How an integration works: built into Macro (`native`), as tools agents call
 * through an MCP server (`mcp`), or through the app's REST API (`api`). Who
 * provides the connection is the Provider column's job.
 */
export type IntegrationKind = 'native' | 'mcp' | 'api';

/**
 * The kinds of what a connection provides: `mcp`, `api`, or both. A
 * provider offering neither gets none rather than a wrong one.
 */
export function surfaceKinds(surfaces: {
  mcp: boolean;
  api: boolean;
}): IntegrationKind[] {
  const kinds: IntegrationKind[] = [];
  if (surfaces.mcp) kinds.push('mcp');
  if (surfaces.api) kinds.push('api');
  return kinds;
}

/** An item's kinds, whether it has one, several, or none. */
export function kindsOf(
  kind: IntegrationKind | readonly IntegrationKind[] | undefined
): readonly IntegrationKind[] {
  return typeof kind === 'string' ? [kind] : (kind ?? []);
}

/** What a row's actions can do with the row itself. */
export type IntegrationRowHandle = {
  /** Opens the details, which lead to the row's `onConnect`. */
  openDetails: () => void;
};

type IntegrationContent = {
  name: string;
  /** The name the settings search reveals the row by, when `name` is translated. */
  target?: string;
  /** Shown right after the name, e.g. a Beta badge. */
  badge?: JSX.Element;
  /** One chip per kind, in order. */
  kind?: IntegrationKind | readonly IntegrationKind[];
  /** Rendered on the row and again in the details. */
  icon: () => JSX.Element;
  /** The accounts connected, shown above the description. */
  accounts?: string;
  /** What it does in Macro. */
  description: string;
  /** The app's own words about itself, shown in the details. */
  about?: string;
  categories: string[];
  /** Owner, access, sync, history and disconnecting. */
  facts: ConnectionFact[];
  status: IntegrationStatus;
  /** Overrides the status word, e.g. "Reconnect required". */
  statusLabel?: string;
  /** Lines under the description (an outage, a nudge to reconnect). */
  notices?: JSX.Element;
  /** Greyed, as an app that can't be connected now. Off rows are always. */
  muted?: boolean;
  /** Connects it from the details; absent when it can't be connected now. */
  onConnect?: () => void;
};

/** One row of the Integrations list. */
export type IntegrationItem = IntegrationContent & {
  id: string;
  /** Who serves it, when it is a connection. */
  source?: ConnectorSource;
  /** Rendered in the row's trailing cell; reads its own reactive state. */
  Actions: Component<IntegrationRowHandle>;
};

function statusWord(
  status: IntegrationStatus,
  label: string | undefined
): string {
  if (label) return label;
  return match(status)
    .with('connected', () => t('settingsIntegrations.statusConnected'))
    .with('attention', () => t('settingsIntegrations.statusNeedsAttention'))
    .with('disconnected', () => t('settingsIntegrations.statusOff'))
    .with('available', () => t('settingsIntegrations.statusNotConnected'))
    .with('checking', () => t('settingsIntegrations.statusChecking'))
    .with('unknown', () => t('settingsIntegrations.statusUnknown'))
    .with('setup', () => t('settingsIntegrations.statusSetUpSeparately'))
    .exhaustive();
}

export function kindWord(kind: IntegrationKind): string {
  return match(kind)
    .with('native', () => t('settingsIntegrations.kindNative'))
    .with('mcp', () => t('settingsIntegrations.kindMcp'))
    .with('api', () => t('settingsIntegrations.kindApi'))
    .exhaustive();
}

/** A kind's chip. MCP and API are proper nouns; their tooltips say more. */
function KindChip(props: { kind: IntegrationKind }) {
  const chip = () =>
    match(props.kind)
      .with('native', () => ({
        label: t('settingsIntegrations.kindNative'),
        title: undefined,
        agents: undefined,
      }))
      .with('mcp', (kind) => ({
        label: 'MCP',
        title: t('settingsIntegrations.kindMcpTitle'),
        agents: kind,
      }))
      .with('api', (kind) => ({
        label: 'API',
        title: t('settingsIntegrations.kindApiTitle'),
        agents: kind,
      }))
      .exhaustive();
  return (
    <Badge
      variant="outline"
      size="xs"
      class="shrink-0 gap-1 text-ink-muted"
      title={chip().title}
      data-kind={chip().agents}
    >
      <KindIcon kind={props.kind} />
      {chip().label}
    </Badge>
  );
}

/** Whether the row is a connection the user holds, in any state. */
export function isHeld(status: IntegrationStatus): boolean {
  return match(status)
    .with('connected', 'attention', 'disconnected', () => true)
    .with('available', 'checking', 'unknown', 'setup', () => false)
    .exhaustive();
}

/** Matches the name, accounts, description and categories, ignoring case. */
export function matchesIntegration(
  item: Pick<IntegrationItem, 'name' | 'description'> &
    Partial<Pick<IntegrationItem, 'accounts' | 'categories'>>,
  query: string
): boolean {
  const needle = query.trim().toLowerCase();
  if (!needle) return true;
  return [
    item.name,
    item.accounts ?? '',
    item.description,
    ...(item.categories ?? []),
  ]
    .join(' ')
    .toLowerCase()
    .includes(needle);
}

/**
 * The list's columns. As the list narrows, who provides the integration moves
 * beside the name first, then its status, so neither is ever lost.
 */
function Columns(props: {
  class?: string;
  children: JSX.Element;
  role: 'row';
  /** Label the settings search reveals this row by. */
  target?: string;
}) {
  return (
    <div
      role={props.role}
      data-settings-target={settingsTarget(props.target)}
      class={cn(
        'grid grid-cols-[minmax(0,1fr)] items-center gap-3',
        '@[480px]/integrations:grid-cols-[minmax(0,1fr)_auto]',
        '@[640px]/integrations:grid-cols-[minmax(0,1fr)_9.5rem_16rem]',
        '@[860px]/integrations:grid-cols-[minmax(0,1fr)_7rem_10.5rem_16rem]',
        props.class
      )}
    >
      {props.children}
    </div>
  );
}

/** The list: its header, then the rows; `after` follows them (the empty state). */
export function IntegrationsTable(props: {
  children: JSX.Element;
  after?: JSX.Element;
}) {
  return (
    <div
      role="table"
      aria-label={t('settingsIntegrations.title')}
      class="@container/integrations -mx-3 flex min-w-0 flex-col"
    >
      <IntegrationsListHeader />
      <div
        role="rowgroup"
        class="flex flex-col [&>[role=row]:not(:first-child)]:border-t [&>[role=row]:not(:first-child)]:border-ink/5"
      >
        {props.children}
      </div>
      {props.after}
    </div>
  );
}

function IntegrationsListHeader() {
  return (
    <Columns
      role="row"
      class="h-8 border-b border-ink/5 px-3 text-xs font-medium text-ink-extra-muted"
    >
      <span role="columnheader">{t('settingsIntegrations.columnName')}</span>
      <span role="columnheader" class="hidden @[860px]/integrations:block">
        {t('settingsIntegrations.columnProvider')}
      </span>
      <span role="columnheader" class="hidden @[640px]/integrations:block">
        {t('settingsIntegrations.columnStatus')}
      </span>
      <span role="columnheader" class="sr-only">
        {t('settingsIntegrations.columnActions')}
      </span>
    </Columns>
  );
}

/** A native integration carries the Rox mark, one agents use a plug. */
function KindIcon(props: { kind: IntegrationKind }) {
  return (
    <Show
      when={props.kind === 'native'}
      fallback={<PlugIcon class="size-3.5 shrink-0" aria-hidden="true" />}
    >
      <RoxLogo class="size-3.5 shrink-0" aria-hidden="true" />
    </Show>
  );
}

/** The status in words, led by its mark. */
function StatusText(props: { status: IntegrationStatus; label?: string }) {
  return (
    <>
      <StatusMark status={props.status} />
      <span class="min-w-0 break-words">
        {statusWord(props.status, props.label)}
      </span>
    </>
  );
}

function StatusMark(props: { status: IntegrationStatus }) {
  return (
    <>
      {match(props.status)
        .with('connected', 'attention', 'disconnected', (state) => (
          <StatusDot state={state} />
        ))
        .with('checking', () => <Spinner size="sm" decorative />)
        .with('available', 'unknown', () => (
          <span
            aria-hidden="true"
            class="inline-block size-2 shrink-0 rounded-full border border-ink-muted"
          />
        ))
        .with('setup', () => null)
        .exhaustive()}
    </>
  );
}

export function IntegrationListRow(
  props: IntegrationContent & {
    /** Who serves it, in the Provider column (beside the name when narrow). */
    provider?: { source: ConnectionSource | undefined; subject: SourceSubject };
    /** The trailing cell. */
    children?: (row: IntegrationRowHandle) => JSX.Element;
  }
) {
  const [detailsOpen, setDetailsOpen] = createSignal(false);
  const [opener, setOpener] = createSignal<HTMLElement>();
  const openDetails = () => {
    const active = document.activeElement;
    setOpener(active instanceof HTMLElement ? active : undefined);
    setDetailsOpen(true);
  };
  return (
    <>
      <Columns
        role="row"
        target={props.target ?? props.name}
        class="min-h-14 rounded-lg px-3 py-2.5 text-sm not-touch:hover:bg-list-hover focus-within:bg-list-hover"
      >
        <div role="cell" class="flex min-w-0 items-start gap-3">
          <span
            aria-hidden="true"
            class={cn(
              'flex size-5 shrink-0 items-center justify-center [&_img]:size-5 [&_svg]:size-5',
              props.muted && 'opacity-50'
            )}
          >
            {props.icon()}
          </span>
          <div class="flex min-w-0 flex-1 flex-col items-start gap-1">
            <div class="flex max-w-full flex-wrap items-center gap-x-2 gap-y-1">
              <span
                class={cn(
                  'min-w-0 break-words font-medium',
                  props.muted ? 'text-ink-muted' : 'text-ink'
                )}
              >
                {props.name}
              </span>
              {props.badge}
              <For each={kindsOf(props.kind)}>
                {(kind) => <KindChip kind={kind} />}
              </For>
              <Show when={props.provider}>
                {(provider) => (
                  <span class="flex min-w-0 @[860px]/integrations:hidden">
                    <SourceBadge
                      source={provider().source}
                      subject={provider().subject}
                    />
                  </span>
                )}
              </Show>
            </div>
            <span class="flex items-center gap-1.5 text-xs text-ink-muted @[640px]/integrations:hidden">
              <StatusText status={props.status} label={props.statusLabel} />
            </span>
            <Show when={props.accounts}>
              <span class="ph-no-capture max-w-full break-words text-xs leading-4.5 text-ink">
                {props.accounts}
              </span>
            </Show>
            <span class="ph-no-capture max-w-full break-words text-xs leading-4.5 text-ink-muted">
              {props.description}
            </span>
            {props.notices}
            <button
              type="button"
              aria-haspopup="dialog"
              aria-label={t('settingsIntegrations.detailsNamed', {
                name: props.name,
              })}
              class="-mx-1 rounded px-1 text-xs font-medium text-ink-muted underline decoration-ink/20 underline-offset-2 outline-none transition-colors hover:text-ink hover:decoration-ink/60 focus-visible:text-ink focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-edge-focus touch:min-h-11"
              onClick={openDetails}
            >
              {t('settingsIntegrations.details')}
            </button>
          </div>
        </div>
        <div
          role="cell"
          class="hidden min-w-0 items-center gap-1.5 text-xs text-ink-muted @[860px]/integrations:flex"
        >
          <Show when={props.provider}>
            {(provider) => (
              <SourceBadge
                source={provider().source}
                subject={provider().subject}
              />
            )}
          </Show>
        </div>
        <div
          role="cell"
          class="hidden min-w-0 items-center gap-1.5 text-xs text-ink-muted @[640px]/integrations:flex"
        >
          <StatusText status={props.status} label={props.statusLabel} />
        </div>
        <div
          role="cell"
          class="flex flex-wrap items-center gap-1 pl-6 @[480px]/integrations:shrink-0 @[480px]/integrations:flex-col @[480px]/integrations:flex-nowrap @[480px]/integrations:items-end @[480px]/integrations:justify-end @[480px]/integrations:pl-0 @[640px]/integrations:flex-row @[640px]/integrations:items-center"
        >
          {props.children?.({ openDetails })}
        </div>
      </Columns>
      <IntegrationDetailsDialog
        open={detailsOpen()}
        onOpenChange={setDetailsOpen}
        opener={opener()}
        icon={detailsOpen() && props.icon()}
        name={props.name}
        meta={
          <>
            <For each={kindsOf(props.kind)}>
              {(kind) => (
                <span class="flex items-center gap-1.5">
                  <KindIcon kind={kind} />
                  {kindWord(kind)}
                </span>
              )}
            </For>
            <span class="flex items-center gap-1.5">
              <StatusText status={props.status} label={props.statusLabel} />
            </span>
          </>
        }
        description={props.description}
        about={props.about}
        notice={
          <Show when={props.provider?.source}>
            {(source) => (
              <SourceNotice
                source={source()}
                subject={props.provider?.subject ?? { app: props.name }}
              />
            )}
          </Show>
        }
        facts={props.facts}
        categories={props.categories}
        onConnect={props.onConnect}
      />
    </>
  );
}

/** Renders an item from the integration sources. */
export function IntegrationItemRow(props: { item: IntegrationItem }) {
  return (
    <IntegrationListRow
      icon={props.item.icon}
      name={props.item.name}
      target={props.item.target}
      badge={props.item.badge}
      kind={props.item.kind}
      accounts={props.item.accounts}
      description={props.item.description}
      about={props.item.about}
      categories={props.item.categories}
      facts={props.item.facts}
      status={props.item.status}
      statusLabel={props.item.statusLabel}
      notices={props.item.notices}
      provider={{
        source: props.item.source,
        subject: { app: props.item.name },
      }}
      onConnect={props.item.onConnect}
      muted={props.item.muted || props.item.status === 'disconnected'}
    >
      {(row) => <props.item.Actions openDetails={row.openDetails} />}
    </IntegrationListRow>
  );
}
