// SolidJS UI contributions for `rox.subagent-codex`.
// All agent and diagnostic strings render strictly as text nodes.

import type { ChatCardProps, ComponentProps } from '@macro-inc/extension-sdk';
import { createSignal, Show } from 'solid-js';
import {
  type DelegationView,
  isValidCodexExecutable,
  requestCancelDelegation,
} from './model';

export function DelegationCard(props: ChatCardProps<DelegationView>) {
  const [cancelling, setCancelling] = createSignal(false);
  const res = () => props.result;

  const onCancel = async () => {
    if (!res()?.delegationId || cancelling()) return;
    setCancelling(true);
    try {
      await requestCancelDelegation(props.host, res().delegationId);
      props.host.ui.toast('ui_cancel_requested');
    } finally {
      setCancelling(false);
    }
  };

  return (
    <section
      data-testid="codex-delegation-card"
      aria-label={props.host.ui.t('aria_delegation_card')}
    >
      <header>
        <strong>{props.host.ui.t('card_name')}</strong>
        <span data-testid="codex-status">
          {props.host.ui.t(`ui_status_${res().stopReason}`)}
        </span>
      </header>
      <Show when={res().answer}>
        {(ans) => <pre data-testid="codex-answer">{ans()}</pre>}
      </Show>
      <Show when={res().diagnostic}>
        {(diag) => <p data-testid="codex-diagnostic">{diag()}</p>}
      </Show>
      <Show when={res().stopReason === 'running'}>
        <button
          type="button"
          disabled={cancelling()}
          aria-label={props.host.ui.t('aria_cancel_delegation')}
          onClick={onCancel}
        >
          {props.host.ui.t('ui_cancel')}
        </button>
      </Show>
    </section>
  );
}

export function SettingsPage(props: ComponentProps) {
  const exe = () =>
    String(props.host.settings.get<string>('executable-path') ?? 'codex');
  const mode = () =>
    String(props.host.settings.get<string>('permission-mode') ?? 'never');
  const valid = () => isValidCodexExecutable(exe());

  return (
    <section
      data-testid="codex-settings-page"
      aria-label={props.host.ui.t('aria_settings_page')}
    >
      <h2>{props.host.ui.t('panel_settings')}</h2>
      <p>{props.host.ui.t('help_overview')}</p>
      <dl>
        <dt>{props.host.ui.t('setting_executable-path_label')}</dt>
        <dd>{exe()}</dd>
        <dt>{props.host.ui.t('setting_permission-mode_label')}</dt>
        <dd>{mode()}</dd>
      </dl>
      <Show when={!valid()}>
        <p role="alert">{props.host.ui.t('diag_executable_invalid')}</p>
      </Show>
    </section>
  );
}
