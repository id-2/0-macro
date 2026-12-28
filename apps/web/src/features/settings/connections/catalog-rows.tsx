import { useImportFlags } from '@app/features/connector-import/primitives/import-flags';
import { t } from '@app/lib/i18n';
import { useInfiniteScrollSentinel } from '@app/lib/primitives/infinite-scroll-sentinel';
import { toast } from '@core/component/Toast/Toast';
import { ConnectorIcon } from '@core/connectors/ConnectorIcon';
import { createConnectAction } from '@core/connectors/connect-action';
import { fireAndForget } from '@core/util/fireAndForget';
import type { CatalogApp, ConnectorCatalogSearch } from '@queries/connectors';
import { catalogAppConnectable } from '@queries/connectors/availability';
import { Button } from '@ui';
import { Spinner } from '@ui/components/Spinner';
import { type Accessor, createSignal, For, Show } from 'solid-js';
import { SettingsRowsSkeleton } from '../components/settings-skeletons';
import { ConnectAction } from '../integration-ui';
import { connectionFacts } from './connection-facts';
import { connectorDescription, ImportAction } from './import-action';
import {
  type IntegrationKind,
  IntegrationListRow,
  surfaceKinds,
} from './integrations-list';
import { catalogNotices, catalogStatusLabel } from './notices';
import { RowNotices } from './row-notices';

/**
 * The badges for a catalog app: what its provider offers where the catalog
 * says (the connector service's providers), otherwise `mcp` as before.
 */
export function catalogKinds(entry: CatalogApp): IntegrationKind[] {
  return entry.surfaces ? surfaceKinds(entry.surfaces) : ['mcp'];
}

/** The directory's categories for an app, at most two. */
function catalogCategories(entry: CatalogApp): string[] {
  return (entry.categories ?? [])
    .map((category) => category.trim())
    .filter(Boolean)
    .slice(0, 2);
}

/**
 * How much of the app catalog the list holds. It stays until the last page is
 * in, so a partial catalog never reads as the whole one.
 */
export function CatalogProgress(props: {
  catalog: ConnectorCatalogSearch;
  count: number;
  /** A search narrows the catalog, so its end isn't the catalog's end. */
  searching: boolean;
}) {
  const query = () => props.catalog.query;
  const text = () => {
    if (props.count === 0) return undefined;
    const params = { count: props.count };
    if (query().isFetching)
      return t('settingsIntegrations.catalogLoadingMore', params);
    if (query().hasNextPage || query().isError)
      return t('settingsIntegrations.catalogPartial', params);
    return props.searching
      ? undefined
      : t('settingsIntegrations.catalogComplete', params);
  };
  return (
    <p
      role="status"
      class="flex min-h-4 items-center gap-1.5 text-xs text-ink-muted"
    >
      <Show when={text()}>
        {(message) => (
          <>
            <Show when={query().isFetching}>
              <Spinner size="sm" decorative />
            </Show>
            {message()}
          </>
        )}
      </Show>
    </p>
  );
}

/** Catalog apps not yet connected, loading more as the list scrolls. */
export function CatalogRows(props: {
  catalog: ConnectorCatalogSearch;
  entries: Accessor<CatalogApp[]>;
}) {
  const [sentinel, setSentinel] = createSignal<HTMLDivElement>();
  const loadMore = () =>
    fireAndForget(props.catalog.query.fetchNextPage(), 'connections-settings');
  useInfiniteScrollSentinel({
    sentinel,
    hasNextPage: () =>
      props.catalog.query.hasNextPage && !props.catalog.query.isError,
    isFetchingNextPage: () => props.catalog.query.isFetching,
    fetchNextPage: loadMore,
  });

  return (
    <>
      <For each={props.entries()}>
        {(entry) => <CatalogRow entry={entry} />}
      </For>
      <Show
        when={
          props.catalog.query.isError && props.catalog.entries().length === 0
        }
      >
        <div class="flex items-center justify-center gap-3 px-3 py-6 text-sm text-ink-muted">
          {t('settingsIntegrations.catalogFailed')}
          <Button
            variant="secondary"
            size="sm"
            onClick={() => props.catalog.query.refetch()}
          >
            {t('common.retry')}
          </Button>
        </div>
      </Show>
      <Show when={props.catalog.incomplete()}>
        <p role="status" class="px-3 py-4 text-sm text-ink-muted">
          {t('settingsIntegrations.catalogIncomplete')}
        </p>
      </Show>
      <Show when={props.catalog.query.isFetching}>
        <SettingsRowsSkeleton
          label={t('settingsIntegrations.catalogLoading')}
          count={3}
          leading="icon"
          control="button"
        />
      </Show>
      <Show when={props.catalog.query.isFetchNextPageError}>
        <div class="flex items-center justify-center gap-3 py-4 text-sm text-ink-muted">
          {t('settingsIntegrations.catalogMoreFailed')}
          <Button variant="secondary" size="sm" onClick={loadMore}>
            {t('common.retry')}
          </Button>
        </div>
      </Show>
      <Show
        when={
          props.catalog.query.hasNextPage &&
          !props.catalog.query.isFetching &&
          !props.catalog.query.isError
        }
      >
        <div ref={setSentinel} class="flex justify-center py-4">
          <Button variant="secondary" size="sm" onClick={loadMore}>
            {t('settingsIntegrations.catalogLoadMore')}
          </Button>
        </div>
      </Show>
    </>
  );
}

function CatalogRow(props: { entry: CatalogApp }) {
  return (
    <Show
      when={catalogAppConnectable(props.entry)}
      fallback={<NotConnectableCatalogRow entry={props.entry} />}
    >
      <AvailableCatalogRow entry={props.entry} />
    </Show>
  );
}

/**
 * An app listed that can't be connected now: greyed, no actions, with the
 * server's notices saying why.
 */
export function NotConnectableCatalogRow(props: { entry: CatalogApp }) {
  return (
    <IntegrationListRow
      icon={() => (
        <ConnectorIcon
          appSlug={props.entry.slug}
          iconUrl={props.entry.iconUrl}
          class="size-5 grayscale"
        />
      )}
      name={props.entry.name}
      kind={catalogKinds(props.entry)}
      description={props.entry.description ?? ''}
      categories={catalogCategories(props.entry)}
      facts={connectionFacts({ kind: 'app', name: props.entry.name })}
      status="available"
      statusLabel={catalogStatusLabel(props.entry)}
      notices={
        <RowNotices
          notices={catalogNotices(props.entry)}
          app={props.entry.name}
        />
      }
      provider={{
        source: props.entry.source,
        subject: { app: props.entry.name },
      }}
      muted
    />
  );
}

function AvailableCatalogRow(props: { entry: CatalogApp }) {
  const name = () => props.entry.name;
  const flagOn = useImportFlags();
  const { connect, busy } = createConnectAction({
    key: () => props.entry.key,
    name,
    onConnected: () =>
      toast.success(t('settingsIntegrations.connectedToast', { name: name() })),
  });
  // Connect opens the details first, and they say when a third party serves
  // the app (see IntegrationDetailsDialog).
  const startConnect = () => fireAndForget(connect(), 'connections-settings');

  return (
    <IntegrationListRow
      icon={() => (
        <ConnectorIcon
          appSlug={props.entry.slug}
          iconUrl={props.entry.iconUrl}
          class="size-5"
        />
      )}
      name={name()}
      kind={catalogKinds(props.entry)}
      description={connectorDescription(props.entry.slug, name(), flagOn)}
      about={props.entry.description ?? undefined}
      categories={catalogCategories(props.entry)}
      facts={connectionFacts({ kind: 'app', name: name() })}
      status="available"
      notices={
        <RowNotices notices={catalogNotices(props.entry)} app={name()} />
      }
      provider={{ source: props.entry.source, subject: { app: name() } }}
      onConnect={startConnect}
    >
      {(row) => (
        <>
          <ImportAction appSlug={props.entry.slug} name={name()} />
          <ConnectAction
            label={t('settingsIntegrations.connect')}
            ariaLabel={
              busy()
                ? t('settingsIntegrations.connectingNamed', { name: name() })
                : t('settingsIntegrations.connectNamed', { name: name() })
            }
            loading={busy()}
            onClick={row.openDetails}
          />
        </>
      )}
    </IntegrationListRow>
  );
}
