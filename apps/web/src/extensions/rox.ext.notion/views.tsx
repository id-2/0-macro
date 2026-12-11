// SolidJS views for `rox.ext.notion` (D18).

import type { ChatCardProps, ComponentProps } from '@macro-inc/extension-sdk';
import { createResource, For, Show } from 'solid-js';
import {
  extractBlockCard,
  loadAttachedPages,
  removeAttachedPage,
} from './model';

export function NotionPageCard(props: ChatCardProps) {
  const t = (key: string) => props.host.ui.t(key);
  const block = () => extractBlockCard(props.result);

  return (
    <article data-extension="rox.ext.notion" data-card="page">
      <Show when={block()} fallback={<p>{t('error_page_not_found')}</p>}>
        {(item) => (
          <div>
            <header>
              <strong>{item().pageTitle}</strong>
              <Show when={item().lastEditedTime}>
                {(ts) => <span>{ts()}</span>}
              </Show>
            </header>
            <p>{item().text}</p>
            <Show when={item().url}>
              {(href) => (
                <a href={href()} rel="noopener noreferrer" target="_blank">
                  {t('action_open_in_notion')}
                </a>
              )}
            </Show>
          </div>
        )}
      </Show>
    </article>
  );
}

export function NotionSettingsPage(props: ComponentProps) {
  const t = (key: string) => props.host.ui.t(key);
  const [pages, { refetch }] = createResource(() =>
    loadAttachedPages(props.host)
  );

  const onRemove = async (pageId: string) => {
    await removeAttachedPage(props.host, pageId);
    await refetch();
  };

  return (
    <section data-extension="rox.ext.notion">
      <h2>{t('page_settings_title')}</h2>
      <p>{t('card_description')}</p>
      <h3>{t('settings_attached_pages')}</h3>
      <Show
        when={(pages() ?? []).length > 0}
        fallback={<p>{t('ui_no_attached_pages')}</p>}
      >
        <ul>
          <For each={pages() ?? []}>
            {(page) => (
              <li>
                <span>{page.title}</span>
                <button
                  type="button"
                  onClick={async () => {
                    await onRemove(page.pageId);
                  }}
                >
                  {t('action_remove')}
                </button>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <p>{t('help_overview')}</p>
    </section>
  );
}
