// SolidJS views for `rox.github-agent` (B04). All external text renders as plain text.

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
  getAllowedRepos,
  loadAllowedItems,
  revokeRepositoryCache,
} from './model';

const listeners = new Set<() => void>();
export const subscribeGithubRefresh = (fn: () => void) => {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
};
export const notifyGithubRefresh = () => {
  for (const fn of listeners) fn();
};
export const clearGithubListeners = () => {
  listeners.clear();
};
export const githubListenerCount = () => listeners.size;

export function GithubItemsPanel(props: ComponentProps): JSX.Element {
  const [query, setQuery] = createSignal('');
  const [items, { refetch }] = createResource(query, (q) =>
    loadAllowedItems(props.host, q)
  );
  onCleanup(
    subscribeGithubRefresh(async () => {
      await refetch();
    })
  );

  const allowed = () => getAllowedRepos(props.host);

  return (
    <div class="flex flex-col gap-2 p-2" data-testid="github-items-panel">
      <div class="flex items-center gap-2">
        <input
          type="search"
          aria-label={props.host.ui.t('command_pick_item')}
          value={query()}
          onInput={(e) => setQuery(e.currentTarget.value)}
        />
        <button
          type="button"
          onClick={async () => {
            await refetch();
          }}
        >
          {props.host.ui.t('ui_refresh')}
        </button>
      </div>
      <Show
        when={allowed().length > 0}
        fallback={<p>{props.host.ui.t('ui_empty_allowlist')}</p>}
      >
        <Show
          when={(items()?.length ?? 0) > 0}
          fallback={<p>{props.host.ui.t('ui_empty_items')}</p>}
        >
          <ul data-testid="github-items-list">
            <For each={items()}>
              {(item) => (
                <li>
                  <span>
                    {item.repo}#{item.number}
                  </span>{' '}
                  <span>{item.title}</span> <span>({item.state})</span>
                </li>
              )}
            </For>
          </ul>
        </Show>
      </Show>
    </div>
  );
}

export function GithubSettingsPage(props: ComponentProps): JSX.Element {
  const allowed = () => getAllowedRepos(props.host);
  return (
    <div class="flex flex-col gap-2" data-testid="github-settings-page">
      <h3>{props.host.ui.t('setting_allowed-repos_label')}</h3>
      <p>{props.host.ui.t('setting_allowed-repos_help')}</p>
      <Show
        when={allowed().length > 0}
        fallback={<p>{props.host.ui.t('ui_empty_allowlist')}</p>}
      >
        <ul>
          <For each={allowed()}>
            {(repo) => (
              <li>
                <span>{repo}</span>{' '}
                <button
                  type="button"
                  onClick={async () => {
                    await revokeRepositoryCache(props.host, repo);
                    notifyGithubRefresh();
                  }}
                >
                  {props.host.ui.t('ui_revoke_repo')}
                </button>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </div>
  );
}
