import { SearchBar } from '@app/components/view-shell';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { connectFailureMessage } from '@core/connectors/connect-failure';
import {
  clearPendingConnectApp,
  type PendingConnectRequest,
  pendingConnectApp,
} from '@core/connectors/pendingConnect';
import { fireAndForget } from '@core/util/fireAndForget';
import PlusIcon from '@icon/system/regular/plus.svg';
import {
  appConnectorKey,
  connectConnector,
  createConnectorCatalogSearch,
  GITHUB_CONNECTOR_KEY,
  readConnectors,
  useConnectorCatalogAppsQuery,
} from '@queries/connectors';
import { makeEventListener } from '@solid-primitives/event-listener';
import { Button, Tabs } from '@ui';
import { ResultAsync } from 'neverthrow';
import {
  type Accessor,
  createEffect,
  createMemo,
  createSignal,
  For,
  on,
  onCleanup,
  Show,
  Suspense,
} from 'solid-js';
import { match } from 'ts-pattern';
import { GRANOLA_APP_SLUG } from '../../granola-connect/core/granola';
import { SettingsRowsSkeleton } from '../components/settings-skeletons';
import { SettingsPage } from '../primitives';
import { AddCustomMcpDialog } from './add-custom-mcp-dialog';
import { AiProviderPage } from './ai-provider';
import { CatalogProgress, CatalogRows } from './catalog-rows';
import {
  aiAppItems,
  type IntegrationItemHosts,
  useAgentProviderItem,
  useEmailItems,
  useGithubItem,
  useGranolaItem,
} from './integration-items';
import {
  type IntegrationItem,
  IntegrationItemRow,
  IntegrationsTable,
  isHeld,
  kindsOf,
  matchesIntegration,
} from './integrations-list';
import { LeftoverRow, leftoverCategories } from './leftover-row';
import {
  type ConnectionsModel,
  CURATED_AI,
  capabilityFor,
  isCuratedAi,
  type Leftover,
  type ProviderId,
} from './model';
import { ConnectorsOutageBanner } from './outage-banner';
import { PreviousAppsCard } from './previous-apps-card';
import { CATALOG_HIDDEN_SLUGS, OWN_ROW_APPS } from './provider-meta';
import { SlackChannelImportFlow } from './slack-channel-import/SlackChannelImportFlow';
import { useConnectionsModel } from './use-connections-model';
import {
  ConnectionsViewProvider,
  createConnectionsViewState,
  useConnectionsView,
} from './view-state';

type IntegrationsViewProps = IntegrationItemHosts & {
  initialProvider?: ProviderId;
};

export function IntegrationsView(props: IntegrationsViewProps) {
  const view = createConnectionsViewState({ provider: props.initialProvider });
  return (
    <ConnectionsViewProvider value={view}>
      <ConnectionsContent {...props} />
    </ConnectionsViewProvider>
  );
}

/**
 * Whether GitHub is connected or only switched off, by the server's answer;
 * unknown reads as not connected.
 */
async function githubAlreadyHeld(): Promise<boolean> {
  const connectors = await ResultAsync.fromPromise(readConnectors(), () => ({
    kind: 'connectors-unavailable' as const,
  }));
  return (
    connectors.isOk() &&
    connectors.value.some(
      (connector) =>
        connector.key === GITHUB_CONNECTOR_KEY &&
        (connector.status === 'connected' || connector.status === 'disabled')
    )
  );
}

/**
 * What users know a requested app as: the catalog name the request carries,
 * a featured app's title, and only failing both its slug.
 */
function appName(requested: PendingConnectRequest): string {
  if (requested.name) return requested.name;
  return isCuratedAi(requested.appSlug)
    ? CURATED_AI[requested.appSlug].title
    : requested.appSlug;
}

function ConnectionsContent(props: IntegrationsViewProps) {
  const { model, ready, error, retry } = useConnectionsModel();
  // A consent finished in the system browser leaves the page visible, so the
  // queries' visibility-based focus refetch never fires on return.
  makeEventListener(window, 'focus', retry);
  // A row inside the overview reads the same list, and mounting it refetches a
  // failed read, which clears the error. Swapping back to the skeleton then
  // would unmount the row and start over, so the first answer keeps it shown.
  const settled = createMemo<boolean>(
    (before) => before || ready() || error(),
    false
  );
  const view = useConnectionsView();
  const [importSlackChannels, setImportSlackChannels] = createSignal(false);
  // External entry points request a connector or the complete channel import flow.
  createEffect(
    on(pendingConnectApp, (requested) => {
      if (!requested) return;
      clearPendingConnectApp();
      if (requested.intent === 'import-slack-channels') {
        setImportSlackChannels(true);
        return;
      }
      fireAndForget(
        connectRequestedApp(requested.appSlug, appName(requested)),
        'connections-settings'
      );
    })
  );
  let disposed = false;
  onCleanup(() => {
    disposed = true;
  });
  async function connectRequestedApp(appSlug: string, name: string) {
    try {
      const key = appConnectorKey(appSlug);
      // A request to connect a GitHub that is already held means its agent
      // tools are switched off: show them instead of connecting again.
      const alreadyHeld =
        key === GITHUB_CONNECTOR_KEY && (await githubAlreadyHeld());
      // The user left Connections while the read was pending; starting
      // authorization now would navigate away from their newer work.
      if (disposed) return;
      if (alreadyHeld) {
        view.openProvider('github');
        return;
      }
      await connectConnector({ key });
    } catch (error) {
      toast.failure(
        connectFailureMessage(
          { error, key: appConnectorKey(appSlug), name },
          t('settingsIntegrations.connectFailed', { name })
        )
      );
    }
  }
  // One value for "no provider page": a keyed `Show` rebuilds its fallback, the
  // whole list, when its condition changes between two falsy values.
  // GitHub's page also holds a setting that needs no connection, so a failed
  // read doesn't close it.
  const openProvider = () => {
    const provider = view.provider();
    return provider && (ready() || (settled() && provider === 'github'))
      ? provider
      : undefined;
  };
  const slackConnected = () =>
    capabilityFor(model(), 'slack')?.status === 'connected';

  return (
    <Show
      when={importSlackChannels()}
      fallback={
        <Show
          when={openProvider()}
          keyed
          fallback={
            <SettingsPage
              title={t('settingsIntegrations.title')}
              description={t('settingsIntegrations.description')}
              bodyClass="mt-6 gap-4"
              contentClass="max-w-none px-8"
            >
              <ConnectorsOutageBanner previousApps={false} />
              <PreviousAppsCard
                onOpenEmailSettings={props.onOpenEmailSettings}
              />
              <Show when={error()}>
                <div
                  role="status"
                  class="flex items-center gap-3 text-sm text-ink-muted"
                >
                  <span class="min-w-0">
                    {t('settingsIntegrations.loadFailed')}
                  </span>
                  <Button variant="secondary" size="sm" onClick={retry}>
                    {t('common.retry')}
                  </Button>
                </div>
              </Show>
              <Show when={settled()} fallback={<IntegrationsSkeleton />}>
                <Suspense fallback={<IntegrationsSkeleton />}>
                  <IntegrationsOverview
                    {...props}
                    model={model}
                    agentToolsAvailable={ready() && !error()}
                  />
                </Suspense>
              </Show>
            </SettingsPage>
          }
        >
          {(provider) => <AiProviderPage model={model()} provider={provider} />}
        </Show>
      }
    >
      <Show
        when={ready()}
        fallback={
          <SettingsRowsSkeleton
            label={t('settingsIntegrations.slackLoadingConnection')}
            count={4}
          />
        }
      >
        <Suspense
          fallback={
            <SettingsRowsSkeleton
              label={t('settingsIntegrations.slackLoadingChannels')}
              count={4}
            />
          }
        >
          <SlackChannelImportFlow
            connected={slackConnected()}
            onBack={() => setImportSlackChannels(false)}
          />
        </Suspense>
      </Show>
    </Show>
  );
}

function leftoverMatches(
  leftover: Leftover,
  query: string,
  description: string | undefined
): boolean {
  return matchesIntegration(
    {
      name: leftover.title,
      accounts: leftover.kind === 'server' ? leftover.subtitle : undefined,
      description: description ?? '',
      categories: leftoverCategories(leftover),
    },
    query
  );
}

/** Which integrations the list shows, by whether and how they work. */
type IntegrationFilter = 'all' | 'connected' | 'native' | 'mcp';

function inFilter(
  filter: IntegrationFilter,
  item: Pick<IntegrationItem, 'kind' | 'status'>
): boolean {
  return match(filter)
    .with('all', () => true)
    .with('connected', () => isHeld(item.status))
    .with('native', () => kindsOf(item.kind).includes('native'))
    .with('mcp', () =>
      kindsOf(item.kind).some((kind) => kind === 'mcp' || kind === 'api')
    )
    .exhaustive();
}

/** The same for a connection without a featured row. */
function inLeftoverFilter(filter: IntegrationFilter, row: Leftover): boolean {
  return filter !== 'connected' || row.status !== 'not-connected';
}

/**
 * Every integration in one list: custom MCP servers first, then those in use,
 * then the rest, then the app catalog. One search filters all of them.
 */
function IntegrationsOverview(
  props: IntegrationsViewProps & {
    model: Accessor<ConnectionsModel>;
    /** False when connector records failed to load. */
    agentToolsAvailable: boolean;
  }
) {
  const [query, setQuery] = createSignal('');
  const [filter, setFilter] = createSignal<IntegrationFilter>('all');
  const [addingCustom, setAddingCustom] = createSignal(false);
  const view = useConnectionsView();
  // The catalog the server returns is the list of apps to connect: featured
  // rows show only once held, and the rest come from the catalog like any
  // other app.
  const catalogApps = useConnectorCatalogAppsQuery();
  // A connected app shows the catalog's description of it.
  const connectedDescription = (leftover: Leftover): string | undefined =>
    leftover.kind === 'app'
      ? (catalogApps.data?.get(leftover.appSlug)?.description ?? undefined)
      : undefined;
  const catalog = createConnectorCatalogSearch(() => CATALOG_HIDDEN_SLUGS);
  const search = (value: string) => {
    setQuery(value);
    catalog.onSearchInput(value);
  };

  const known = () => props.agentToolsAvailable;
  const agentTools = [
    useAgentProviderItem(props.model, 'slack', known),
    useAgentProviderItem(props.model, 'linear', known),
    useAgentProviderItem(props.model, 'notion', known),
  ];
  const emailItems = useEmailItems(props);
  const granola = useGranolaItem();
  const otherItems = [
    useGithubItem(props.model, known),
    ...agentTools,
    granola,
    ...aiAppItems(props),
  ];
  const held = (item: IntegrationItem) =>
    agentTools.includes(item)
      ? props.model().capabilities.some((row) => row.provider === item.id)
      : props
          .model()
          .leftovers.some(
            (row) => row.kind === 'app' && row.appSlug === GRANOLA_APP_SLUG
          );
  const featured = (item: IntegrationItem) =>
    agentTools.includes(item) || item === granola;
  const matching = () =>
    [...emailItems(), ...otherItems].filter(
      (item) =>
        inFilter(filter(), item) &&
        (!featured(item) || held(item)) &&
        matchesIntegration(item, query())
    );
  const inUse = () => matching().filter((item) => isHeld(item.status));
  const available = () => matching().filter((item) => !isHeld(item.status));
  const leftovers = () =>
    filter() === 'native'
      ? []
      : props
          .model()
          .leftovers.filter(
            (row) =>
              inLeftoverFilter(filter(), row) &&
              leftoverMatches(row, query(), connectedDescription(row))
          );
  // Servers the user added themselves lead the list.
  const customLeftovers = () =>
    leftovers().filter((leftover) => leftover.kind === 'server');
  // An app with a row of its own above (Granola) shows only there.
  const otherLeftovers = () =>
    leftovers().filter(
      (leftover) =>
        leftover.kind === 'app' && !OWN_ROW_APPS.has(leftover.appSlug)
    );

  // Every app the user holds already has a row above.
  const alreadyHave = createMemo(
    () =>
      new Set<string>([
        ...props.model().capabilities.map((row) => row.provider),
        ...props
          .model()
          .leftovers.flatMap((leftover) =>
            leftover.kind === 'app' ? [leftover.appSlug] : []
          ),
      ])
  );
  const catalogSearched = () =>
    !catalog.query.isPlaceholderData &&
    catalog.search().trim() === query().trim();
  // The catalog holds apps agents use, so it belongs to those views.
  const showCatalog = () =>
    props.agentToolsAvailable && (filter() === 'all' || filter() === 'mcp');
  const catalogEntries = createMemo(() =>
    showCatalog()
      ? catalog.entries().filter(
          (entry) =>
            !alreadyHave().has(entry.slug) &&
            // The server searched for what is typed: its matches stand (it
            // finds an app by its name and description). Until then, narrow
            // the shown page here.
            (catalogSearched() ||
              matchesIntegration(
                {
                  name: entry.name,
                  description: [entry.description ?? '', entry.slug].join(' '),
                },
                query()
              ))
        )
      : []
  );
  const nothingMatches = () =>
    matching().length === 0 &&
    customLeftovers().length === 0 &&
    otherLeftovers().length === 0 &&
    catalogEntries().length === 0 &&
    !(showCatalog() && (catalog.query.isFetching || catalog.query.isError));
  const filterHint = () =>
    match(filter())
      .with('native', () => t('settingsIntegrations.filterNativeHint'))
      .with('mcp', () => t('settingsIntegrations.filterMcpHint'))
      .with('all', 'connected', () => undefined)
      .exhaustive();

  return (
    <>
      <div class="flex flex-wrap items-center gap-2">
        <SearchBar
          size="sm"
          label={t('settingsIntegrations.search')}
          placeholder={t('settingsIntegrations.search')}
          value={query()}
          onValueChange={search}
          onEscape={() => search('')}
          class="min-w-48 flex-1"
        />
        <Show when={props.agentToolsAvailable}>
          <Button
            variant="secondary"
            size="md"
            onClick={() => setAddingCustom(true)}
          >
            <PlusIcon class="size-4" />
            {t('settingsIntegrations.addCustom')}
          </Button>
        </Show>
      </div>
      <div class="flex flex-col gap-2">
        <Tabs
          size="sm"
          class="max-w-full flex-wrap"
          aria-label={t('settingsIntegrations.filterLabel')}
          value={filter()}
          onChange={setFilter}
          options={[
            { value: 'all', label: t('settingsIntegrations.filterAll') },
            {
              value: 'connected',
              label: t('settingsIntegrations.filterConnected'),
            },
            { value: 'native', label: t('settingsIntegrations.filterNative') },
            { value: 'mcp', label: t('settingsIntegrations.filterMcp') },
          ]}
        />
        <Show when={filterHint()}>
          {(hint) => <p class="text-sm text-ink-muted">{hint()}</p>}
        </Show>
        <Show when={showCatalog()}>
          <CatalogProgress
            catalog={catalog}
            count={catalogEntries().length}
            searching={query().trim() !== ''}
          />
        </Show>
      </div>
      <IntegrationsTable
        after={
          <Show when={nothingMatches()}>
            <p class="px-3 py-6 text-sm text-ink-muted">
              {query().trim()
                ? t('settingsIntegrations.noMatches', {
                    query: query().trim(),
                  })
                : t('settingsIntegrations.noneInFilter')}
            </p>
          </Show>
        }
      >
        <For each={customLeftovers()}>
          {(leftover) => (
            <LeftoverRow
              leftover={leftover}
              description={connectedDescription(leftover)}
            />
          )}
        </For>
        <For each={inUse()}>{(item) => <IntegrationItemRow item={item} />}</For>
        <For each={otherLeftovers()}>
          {(leftover) => (
            <LeftoverRow
              leftover={leftover}
              description={connectedDescription(leftover)}
            />
          )}
        </For>
        <For each={available()}>
          {(item) => <IntegrationItemRow item={item} />}
        </For>
        <Show when={showCatalog()}>
          <CatalogRows catalog={catalog} entries={catalogEntries} />
        </Show>
      </IntegrationsTable>
      <AddCustomMcpDialog
        open={addingCustom()}
        onOpenChange={setAddingCustom}
        onAdded={view.showOverview}
      />
    </>
  );
}

function IntegrationsSkeleton() {
  return (
    <SettingsRowsSkeleton
      label={t('settingsIntegrations.loading')}
      count={6}
      leading="icon"
      control="button"
    />
  );
}
