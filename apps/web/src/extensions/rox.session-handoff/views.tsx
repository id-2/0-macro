// SolidJS views for `rox.session-handoff` (B15).

import type { ChatCardProps, ComponentProps } from '@macro-inc/extension-sdk';
import { For, type JSX, Show } from 'solid-js';
import type { HandoffSummary } from './model';

function isHandoffResult(val: unknown): val is { record: HandoffSummary } {
  return typeof val === 'object' && val !== null && 'record' in val;
}

export function HandoffPanel(props: ComponentProps): JSX.Element {
  return (
    <div class="flex flex-col gap-2 p-2" data-testid="session-handoff-panel">
      <h3>{props.host.ui.t('preview_title')}</h3>
      <p>{props.host.ui.t('help_overview')}</p>
    </div>
  );
}

export function HandoffCard(props: ChatCardProps): JSX.Element {
  return (
    <Show
      when={isHandoffResult(props.result) ? props.result.record : undefined}
    >
      {(rec) => (
        <div
          class="flex flex-col gap-1 rounded border p-2"
          data-testid="session-handoff-card"
        >
          <div>
            {props.host.ui.t('card_from', { session: rec().sourceSessionId })}
          </div>
          <div>
            {props.host.ui.t('card_to', { session: rec().targetSessionId })}
          </div>
          <div>{props.host.ui.t(`status_${rec().status}`)}</div>
          <Show when={rec().excluded.length > 0}>
            <div data-testid="handoff-excluded-list">
              <span>{props.host.ui.t('preview_excluded')}</span>
              <ul>
                <For each={rec().excluded}>
                  {(ex) => (
                    <li>
                      {ex.label}: {props.host.ui.t(`excluded_${ex.reason}`)}
                    </li>
                  )}
                </For>
              </ul>
            </div>
          </Show>
        </div>
      )}
    </Show>
  );
}

export function HandoffSettingsPage(props: ComponentProps): JSX.Element {
  return (
    <div data-testid="session-handoff-settings">
      <h3>{props.host.ui.t('panel_settings')}</h3>
      <p>{props.host.ui.t('help_overview')}</p>
    </div>
  );
}
