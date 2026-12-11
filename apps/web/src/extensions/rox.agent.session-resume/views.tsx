// SolidJS UI contributions for `rox.agent.session-resume`.

import type { ChatCardProps, ComponentProps } from '@macro-inc/extension-sdk';
import { createResource, createSignal, For, onCleanup, Show } from 'solid-js';
import {
  confirmResume,
  dismissResume,
  isValidConcurrency,
  loadMarkers,
  type ResumeStatusResult,
} from './model';
import { subscribeRefresh } from './refresh';

export function RecoveryCard(props: ChatCardProps<ResumeStatusResult>) {
  const items = () => props.result?.items ?? [];
  const pending = () =>
    items().filter((item) => item.status === 'awaiting-decision');
  const [selected, setSelected] = createSignal<Record<string, boolean>>({});
  const [busy, setBusy] = createSignal(false);

  const isSelected = (sid: string) => selected()[sid] ?? true;

  const toggle = (sid: string) => {
    setSelected((prev) => ({ ...prev, [sid]: !(prev[sid] ?? true) }));
  };

  const onContinue = async () => {
    if (busy()) return;
    setBusy(true);
    try {
      const toResume = pending()
        .filter((i) => isSelected(i.sessionId))
        .map((i) => i.sessionId);
      const toDismiss = pending()
        .filter((i) => !isSelected(i.sessionId))
        .map((i) => i.sessionId);
      await confirmResume(props.host, toResume);
      await dismissResume(props.host, toDismiss);
      props.host.ui.toast('ui_resume_confirmed');
    } finally {
      setBusy(false);
    }
  };

  const onDismissAll = async () => {
    if (busy()) return;
    setBusy(true);
    try {
      await dismissResume(
        props.host,
        pending().map((i) => i.sessionId)
      );
      props.host.ui.toast('ui_resume_dismissed');
    } finally {
      setBusy(false);
    }
  };

  return (
    <section
      data-testid="session-resume-card"
      aria-label={props.host.ui.t('aria_recovery_card')}
    >
      <header>
        <strong>{props.host.ui.t('ui_card_title')}</strong>
      </header>
      <Show
        when={items().length > 0}
        fallback={<p>{props.host.ui.t('ui_no_interrupted')}</p>}
      >
        <ul>
          <For each={items()}>
            {(item) => (
              <li data-testid={`resume-item-${item.sessionId}`}>
                <Show when={item.status === 'awaiting-decision'}>
                  <input
                    type="checkbox"
                    checked={isSelected(item.sessionId)}
                    aria-label={props.host.ui.t('aria_select_session', {
                      title: item.title,
                    })}
                    onChange={() => toggle(item.sessionId)}
                  />
                </Show>
                <span>{item.title}</span>
                <span>{props.host.ui.t(`ui_status_${item.status}`)}</span>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <Show when={pending().length > 0}>
        <div>
          <button
            type="button"
            disabled={busy()}
            data-testid="resume-continue-btn"
            aria-label={props.host.ui.t('aria_continue_selected')}
            onClick={onContinue}
          >
            {props.host.ui.t('ui_card_continue')}
          </button>
          <button
            type="button"
            disabled={busy()}
            data-testid="resume-dismiss-btn"
            aria-label={props.host.ui.t('aria_dismiss_all')}
            onClick={onDismissAll}
          >
            {props.host.ui.t('ui_card_dismiss')}
          </button>
        </div>
      </Show>
    </section>
  );
}

export function RecoveryPanel(props: ComponentProps) {
  const [markers, { refetch }] = createResource(() => loadMarkers(props.host));
  const unsub = subscribeRefresh(async () => {
    await refetch();
  });
  onCleanup(unsub);

  return (
    <section
      data-testid="session-resume-panel"
      aria-label={props.host.ui.t('aria_recovery_panel')}
    >
      <h2>{props.host.ui.t('panel_recovery')}</h2>
      <Show
        when={(markers() ?? []).length > 0}
        fallback={<p>{props.host.ui.t('ui_no_interrupted')}</p>}
      >
        <ul>
          <For each={markers() ?? []}>
            {(item) => (
              <li>
                <span>{item.title}</span>
                <span>{props.host.ui.t(`ui_status_${item.status}`)}</span>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </section>
  );
}

export function SettingsPage(props: ComponentProps) {
  const policy = () =>
    String(props.host.settings.get<string>('policy') ?? 'resume');
  const repeatPolicy = () =>
    String(props.host.settings.get<string>('repeat-policy') ?? 'ask');
  const concurrency = () =>
    Number(props.host.settings.get<number>('concurrency') ?? 2);

  return (
    <section
      data-testid="session-resume-settings"
      aria-label={props.host.ui.t('aria_settings_page')}
    >
      <h2>{props.host.ui.t('panel_settings')}</h2>
      <p>{props.host.ui.t('help_overview')}</p>
      <dl>
        <dt>{props.host.ui.t('setting_policy_label')}</dt>
        <dd>{policy()}</dd>
        <dt>{props.host.ui.t('setting_repeat-policy_label')}</dt>
        <dd>{repeatPolicy()}</dd>
        <dt>{props.host.ui.t('setting_concurrency_label')}</dt>
        <dd>{String(concurrency())}</dd>
      </dl>
      <Show when={!isValidConcurrency(concurrency())}>
        <p role="alert">{props.host.ui.t('diag_concurrency_invalid')}</p>
      </Show>
    </section>
  );
}
