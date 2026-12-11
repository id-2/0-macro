// SolidJS views for `rox.session-search` (D02): split search panel with ACL-filtered
// autocomplete suggestions + jump-to-message action, and settings view.

import type { ComponentProps } from '@macro-inc/extension-sdk';
import {
  createResource,
  createSignal,
  For,
  type JSX,
  onCleanup,
  Show,
} from 'solid-js';
import {
  buildSuggestions,
  type GotoTarget,
  listRecentQueries,
  loadAccessibleSessions,
  recordRecentQuery,
  type SearchableMessage,
  type SearchHit,
  type SearchScope,
  searchAccessibleMessages,
} from './model';
import { subscribeRefresh } from './refresh';

export interface ResultsPanelProps extends ComponentProps {
  readonly messages?: readonly SearchableMessage[];
  readonly onJump?: (target: GotoTarget) => void;
}

export function ResultsPanel(props: ResultsPanelProps): JSX.Element {
  const [query, setQuery] = createSignal('');
  const [hits, setHits] = createSignal<readonly SearchHit[]>([]);
  const [capped, setCapped] = createSignal(false);
  const [selected, setSelected] = createSignal<GotoTarget | undefined>(
    undefined
  );
  const [searched, setSearched] = createSignal(false);

  const [sessions, { refetch }] = createResource(() =>
    loadAccessibleSessions(props.host)
  );
  const [recent, { refetch: refetchRecent }] = createResource(() =>
    listRecentQueries(props.host)
  );

  onCleanup(
    subscribeRefresh(async () => {
      await refetch();
    })
  );

  const accessibleIds = () => new Set((sessions() ?? []).map((s) => s.ref.id));
  const scope = () =>
    (props.host.settings.get<string>('scope') as SearchScope | undefined) ??
    'same-project';
  const maxResults = () =>
    props.host.settings.get<number>('max-search-results') ?? 50;

  const suggestions = () =>
    buildSuggestions(accessibleIds(), props.messages ?? [], query(), 6);

  async function runSearch(phrase: string): Promise<void> {
    setQuery(phrase);
    const outcome = searchAccessibleMessages(
      accessibleIds(),
      props.messages ?? [],
      phrase,
      {
        maxResults: maxResults(),
        scope: scope(),
      }
    );
    setHits(outcome.hits);
    setCapped(outcome.capped);
    setSearched(true);
    if (outcome.query.length > 0) {
      await recordRecentQuery(props.host, outcome.query, outcome.hits.length);
      await refetchRecent();
    }
  }

  function jumpTo(target: GotoTarget): void {
    setSelected(target);
    props.onJump?.(target);
  }

  return (
    <div
      class="flex flex-col gap-3 p-3 text-sm"
      data-testid="session-search-panel"
    >
      <div class="flex gap-2">
        <input
          type="search"
          class="flex-1 rounded border border-edge px-2 py-1"
          aria-label={props.host.ui.t('ui_query_aria')}
          placeholder={props.host.ui.t('ui_query_placeholder')}
          value={query()}
          onInput={(e) => setQuery(e.currentTarget.value)}
        />
        <button
          type="button"
          class="rounded bg-accent px-3 py-1 text-accent-contrast"
          onClick={async () => {
            await runSearch(query());
          }}
        >
          {props.host.ui.t('ui_search_button')}
        </button>
      </div>

      <Show when={suggestions().length > 0}>
        <section
          class="flex flex-wrap items-center gap-1"
          data-testid="session-search-suggestions"
        >
          <span class="text-xs text-ink-muted">
            {props.host.ui.t('ui_suggestions_label')}:
          </span>
          <For each={suggestions()}>
            {(item) => (
              <button
                type="button"
                class="rounded border border-edge px-1.5 py-0.5 text-xs"
                onClick={async () => {
                  await runSearch(item);
                }}
              >
                {item}
              </button>
            )}
          </For>
        </section>
      </Show>

      <Show when={capped()}>
        <p class="text-xs text-ink-muted" role="status">
          {props.host.ui.t('ui_capped_results')}
        </p>
      </Show>

      <Show when={selected()}>
        {(target) => (
          <p
            class="text-xs text-ink-muted"
            data-testid="session-search-selected"
          >
            {props.host.ui.t('ui_selected_message', {
              messageId: target().messageId,
              sessionId: target().sessionId,
            })}
          </p>
        )}
      </Show>

      <Show
        when={hits().length > 0}
        fallback={
          <Show when={searched()}>
            <p
              class="text-xs text-ink-muted"
              data-testid="session-search-empty"
            >
              {props.host.ui.t('ui_empty_results')}
            </p>
          </Show>
        }
      >
        <div class="text-xs text-ink-muted">
          {props.host.ui.t('ui_results_count', { count: hits().length })}
        </div>
        <ul class="flex flex-col gap-2" data-testid="session-search-hits">
          <For each={hits()}>
            {(hit) => (
              <li class="flex flex-col gap-1 rounded border border-edge p-2">
                <div class="flex items-center justify-between gap-2">
                  <span class="font-medium">{hit.sessionTitle}</span>
                  <button
                    type="button"
                    class="text-xs underline"
                    onClick={() => jumpTo(hit.goto)}
                  >
                    {props.host.ui.t('ui_jump_to_message')}
                  </button>
                </div>
                <p class="text-xs text-ink-muted">{hit.snippet}</p>
              </li>
            )}
          </For>
        </ul>
      </Show>

      <Show when={(recent() ?? []).length > 0}>
        <section
          class="flex flex-col gap-1"
          data-testid="session-search-recent"
        >
          <span class="text-xs text-ink-muted">
            {props.host.ui.t('ui_recent_queries')}
          </span>
          <div class="flex flex-wrap gap-1">
            <For each={recent()}>
              {(item) => (
                <button
                  type="button"
                  class="rounded border border-edge px-1.5 py-0.5 text-xs"
                  onClick={async () => {
                    await runSearch(item);
                  }}
                >
                  {item}
                </button>
              )}
            </For>
          </div>
        </section>
      </Show>
    </div>
  );
}

export function SettingsPage(props: ComponentProps): JSX.Element {
  const scope = () =>
    props.host.settings.get<string>('scope') ?? 'same-project';
  const maxResults = () =>
    props.host.settings.get<number>('max-search-results') ?? 50;
  const timeoutMs = () =>
    props.host.settings.get<number>('search-timeout-ms') ?? 15000;
  const hasPerm = () => props.host.permissions.has('sessions.read');
  return (
    <div
      class="flex flex-col gap-2 text-sm"
      data-testid="session-search-settings"
    >
      <span>{props.host.ui.t('ui_scope_badge', { scope: scope() })}</span>
      <span class="text-xs text-ink-muted">
        {props.host.ui.t('setting_max-search-results_label')}: {maxResults()}
      </span>
      <span class="text-xs text-ink-muted">
        {props.host.ui.t('setting_search-timeout-ms_label')}: {timeoutMs()}
      </span>
      <Show
        when={hasPerm()}
        fallback={
          <span role="alert" class="text-xs">
            {props.host.ui.t('error_permission_denied')}
          </span>
        }
      >
        <span class="text-xs text-ink-muted">
          {props.host.ui.t('ui_diag_ok')}
        </span>
      </Show>
    </div>
  );
}
