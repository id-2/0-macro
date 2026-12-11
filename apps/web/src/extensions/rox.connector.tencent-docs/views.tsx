// SolidJS views for `rox.connector.tencent-docs` (D29).

import type { ChatCardProps, ComponentProps } from '@macro-inc/extension-sdk';
import { For, Show } from 'solid-js';
import { currentAccessMode, extractTableData } from './model';

export function TencentDocsCard(props: ChatCardProps) {
  const t = (key: string) => props.host.ui.t(key);
  const table = () => extractTableData(props.result);

  return (
    <article data-extension="rox.connector.tencent-docs" data-card="table">
      <Show when={table()} fallback={<p>{t('error_read_only')}</p>}>
        {(item) => (
          <div>
            <header>
              <strong>{item().title}</strong>
              <span>
                {item().accessMode === 'read-only'
                  ? t('mode_read_only')
                  : t('mode_read_write')}
              </span>
            </header>
            <table>
              <caption class="sr-only">{item().title}</caption>
              <Show when={item().headers.length > 0}>
                <thead>
                  <tr>
                    <For each={item().headers}>
                      {(h) => <th scope="col">{h}</th>}
                    </For>
                  </tr>
                </thead>
              </Show>
              <tbody>
                <For each={item().rows}>
                  {(row) => (
                    <tr>
                      <For each={row}>{(cell) => <td>{cell}</td>}</For>
                    </tr>
                  )}
                </For>
              </tbody>
            </table>
          </div>
        )}
      </Show>
    </article>
  );
}

export function TencentDocsSettingsPage(props: ComponentProps) {
  const t = (key: string) => props.host.ui.t(key);
  const mode = () => currentAccessMode(props.host);
  const connected = () => props.host.permissions.has('connections.use');

  return (
    <section data-extension="rox.connector.tencent-docs">
      <h2>{t('account_title')}</h2>
      <p>{t('card_description')}</p>
      <p>{connected() ? t('status_connected') : t('status_disconnected')}</p>
      <p>
        {t('setting_access_mode_label')}:{' '}
        {mode() === 'read-only' ? t('mode_read_only') : t('mode_read_write')}
      </p>
      <p>{t('help_sign_out')}</p>
      <p>{t('help_browser')}</p>
    </section>
  );
}
