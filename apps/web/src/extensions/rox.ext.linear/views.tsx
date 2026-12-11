// SolidJS views for `rox.ext.linear` (D17).

import type { ChatCardProps, ComponentProps } from '@macro-inc/extension-sdk';
import { For, Show } from 'solid-js';
import { extractIssueData } from './model';

export function LinearIssueCard(props: ChatCardProps) {
  const t = (key: string) => props.host.ui.t(key);
  const issue = () => extractIssueData(props.result);

  return (
    <article data-extension="rox.ext.linear" data-card="issue">
      <Show when={issue()} fallback={<p>{t('error_issue_not_found')}</p>}>
        {(item) => (
          <div>
            <header>
              <strong>{item().key}</strong>
              <span>{item().title}</span>
            </header>
            <dl>
              <Show when={item().state}>
                {(state) => (
                  <>
                    <dt>{t('field_state')}</dt>
                    <dd>{state()}</dd>
                  </>
                )}
              </Show>
              <Show when={item().assignee}>
                {(assignee) => (
                  <>
                    <dt>{t('field_assignee')}</dt>
                    <dd>{assignee()}</dd>
                  </>
                )}
              </Show>
              <Show when={item().priority}>
                {(priority) => (
                  <>
                    <dt>{t('field_priority')}</dt>
                    <dd>{priority()}</dd>
                  </>
                )}
              </Show>
            </dl>
            <Show when={(item().labels ?? []).length > 0}>
              <ul>
                <For each={item().labels ?? []}>
                  {(label) => <li>{label}</li>}
                </For>
              </ul>
            </Show>
            <Show when={item().url}>
              {(href) => (
                <a href={href()} rel="noopener noreferrer" target="_blank">
                  {t('action_open_in_linear')}
                </a>
              )}
            </Show>
          </div>
        )}
      </Show>
    </article>
  );
}

export function LinearSettingsPage(props: ComponentProps) {
  const t = (key: string) => props.host.ui.t(key);
  const hasAccess = () => props.host.permissions.has('connections.use');
  const fields = () =>
    String(props.host.settings.get('issue-card-fields') ?? 'state,assignee');

  return (
    <section data-extension="rox.ext.linear">
      <h2>{t('page_settings_title')}</h2>
      <p>{t('card_description')}</p>
      <p>{hasAccess() ? t('status_connected') : t('error_consent_revoked')}</p>
      <p>
        {t('setting_issue_card_fields_label')}: {fields()}
      </p>
      <p>{t('help_overview')}</p>
    </section>
  );
}
