// SolidJS UI contributions for `rox.agent.action-review`.

import type { ChatCardProps, ComponentProps } from '@macro-inc/extension-sdk';
import { createResource, For, onCleanup, Show } from 'solid-js';
import { loadReviews, type ReviewStatusResult } from './model';
import { subscribeRefresh } from './refresh';

export function ReviewCard(props: ChatCardProps<ReviewStatusResult>) {
  const reviews = () => props.result?.reviews ?? [];

  return (
    <section
      data-testid="action-review-card"
      aria-label={props.host.ui.t('aria_review_card')}
    >
      <header>
        <strong>{props.host.ui.t('card_name')}</strong>
      </header>
      <Show
        when={reviews().length > 0}
        fallback={<p>{props.host.ui.t('ui_no_reviews')}</p>}
      >
        <ul>
          <For each={reviews()}>
            {(item) => (
              <li data-testid={`review-row-${item.callId}`}>
                <span>{item.toolName}</span>
                <span>
                  {props.host.ui.t(`ui_effective_${item.effectiveVerdict}`)}
                </span>
                <Show when={item.reason}>{(r) => <span>{r()}</span>}</Show>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </section>
  );
}

export function ReviewPanel(props: ComponentProps) {
  const sessionId = () =>
    props.target?.type === 'agent-session' ? props.target.id : undefined;
  const [items, { refetch }] = createResource(sessionId, (sid) =>
    loadReviews(props.host, sid)
  );

  const sid = sessionId();
  if (sid) {
    const unsub = subscribeRefresh(sid, async () => {
      await refetch();
    });
    onCleanup(unsub);
  }

  return (
    <section
      data-testid="action-review-panel"
      aria-label={props.host.ui.t('aria_review_panel')}
    >
      <h2>{props.host.ui.t('panel_review')}</h2>
      <p>{props.host.ui.t('ui_host_wins_note')}</p>
      <Show
        when={(items() ?? []).length > 0}
        fallback={<p>{props.host.ui.t('ui_no_reviews')}</p>}
      >
        <ul>
          <For each={items() ?? []}>
            {(item) => (
              <li>
                <strong>{item.toolName}</strong>
                <span>
                  {props.host.ui.t(`ui_effective_${item.effectiveVerdict}`)}
                </span>
                <Show when={item.reason}>{(r) => <span>{r()}</span>}</Show>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </section>
  );
}

export function SettingsPage(props: ComponentProps) {
  const mode = () =>
    String(props.host.settings.get<string>('mode') ?? 'recommend');
  const scope = () =>
    String(
      props.host.settings.get<string>('reviewed-tools') ?? 'write-and-external'
    );

  return (
    <section
      data-testid="action-review-settings"
      aria-label={props.host.ui.t('aria_settings_page')}
    >
      <h2>{props.host.ui.t('panel_settings')}</h2>
      <p>{props.host.ui.t('help_overview')}</p>
      <dl>
        <dt>{props.host.ui.t('setting_mode_label')}</dt>
        <dd>{mode()}</dd>
        <dt>{props.host.ui.t('setting_reviewed-tools_label')}</dt>
        <dd>{scope()}</dd>
      </dl>
    </section>
  );
}
