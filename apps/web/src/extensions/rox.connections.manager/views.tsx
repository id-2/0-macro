// SolidJS UI for `rox.connections.manager` (D15). All text goes through `host.ui.t`.

import type { ComponentProps } from '@macro-inc/extension-sdk';
import { createResource, createSignal, For, Show } from 'solid-js';
import { emptyDraft } from './form';
import {
  loadManagedServers,
  type ManagedServer,
  removeManagedServer,
  saveManagedServer,
  toggleManagedServer,
} from './model';

export function ConnectionsPage(props: ComponentProps) {
  const t = (key: string, values?: Record<string, string | number>) =>
    props.host.ui.t(key, values);
  const [servers, { refetch }] = createResource(() =>
    loadManagedServers(props.host)
  );
  const [name, setName] = createSignal('');
  const [url, setUrl] = createSignal('');
  const [statusMessage, setStatusMessage] = createSignal<string | null>(null);
  const [errorMessage, setErrorMessage] = createSignal<string | null>(null);

  const onAdd = async (event: Event) => {
    event.preventDefault();
    setErrorMessage(null);
    setStatusMessage(null);
    const draft = { ...emptyDraft(), name: name().trim(), url: url().trim() };
    const res = await saveManagedServer(props.host, draft, true, false);
    if (!res.ok) {
      const first = res.problems[0];
      if (first === 'host-not-allowed')
        setErrorMessage(t('error_host_not_allowed'));
      else if (first === 'name-taken') setErrorMessage(t('error_name_taken'));
      else setErrorMessage(t('error_invalid_draft'));
      return;
    }
    setName('');
    setUrl('');
    setStatusMessage(t('ui_server_added', { name: res.server.serverName }));
    await refetch();
  };

  const onToggle = async (server: ManagedServer) => {
    await toggleManagedServer(props.host, server.serverName, !server.enabled);
    await refetch();
  };

  const onRemove = async (serverName: string) => {
    await removeManagedServer(props.host, serverName);
    await refetch();
  };

  return (
    <section data-extension="rox.connections.manager">
      <h2>{t('page_connections_title')}</h2>
      <p>{t('card_summary')}</p>

      <form onSubmit={onAdd}>
        <label>
          {t('form_name_label')}
          <input
            type="text"
            aria-label={t('form_name_label')}
            value={name()}
            onInput={(e) => setName(e.currentTarget.value)}
          />
        </label>
        <label>
          {t('form_url_label')}
          <input
            type="url"
            aria-label={t('form_url_label')}
            value={url()}
            onInput={(e) => setUrl(e.currentTarget.value)}
          />
        </label>
        <button type="submit">{t('action_add')}</button>
      </form>

      <Show when={errorMessage()}>{(msg) => <p role="alert">{msg()}</p>}</Show>
      <Show when={statusMessage()}>
        {(msg) => <p role="status">{msg()}</p>}
      </Show>

      <Show
        when={(servers() ?? []).length > 0}
        fallback={<p>{t('ui_empty')}</p>}
      >
        <ul>
          <For each={servers() ?? []}>
            {(server) => (
              <li>
                <span>{server.serverName}</span>
                <span>{server.url}</span>
                <span>
                  {server.enabled ? t('status_enabled') : t('status_disabled')}
                </span>
                <button
                  type="button"
                  onClick={async () => {
                    await onToggle(server);
                  }}
                >
                  {server.enabled ? t('action_disable') : t('action_enable')}
                </button>
                <button
                  type="button"
                  onClick={async () => {
                    await onRemove(server.serverName);
                  }}
                >
                  {t('action_remove')}
                </button>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </section>
  );
}
