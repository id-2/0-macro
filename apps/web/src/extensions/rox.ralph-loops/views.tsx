// SolidJS UI contributions for `rox.ralph-loops`.

import type { ChatCardProps, ComponentProps } from '@macro-inc/extension-sdk';
import { createSignal, For, Show } from 'solid-js';
import {
  isValidMaxRounds,
  type RalphCardResult,
  requestStopRun,
} from './model';

export function RalphCard(props: ChatCardProps<RalphCardResult>) {
  const [stopping, setStopping] = createSignal(false);
  const res = () => props.result;

  const onStop = async () => {
    if (!res()?.runId || stopping()) return;
    setStopping(true);
    try {
      await requestStopRun(props.host, res().runId);
      props.host.ui.toast('ui_stop_requested');
    } finally {
      setStopping(false);
    }
  };

  return (
    <section
      data-testid="ralph-run-card"
      aria-label={props.host.ui.t('aria_ralph_card')}
    >
      <header>
        <strong>{props.host.ui.t('card_name')}</strong>
        <span data-testid="ralph-status">
          {props.host.ui.t(`ui_status_${res().result.status}`, {
            rounds: res().result.roundsStarted,
          })}
        </span>
      </header>
      <p data-testid="ralph-rounds">
        {props.host.ui.t('ui_agents_started', { count: res().agentsStarted })}
      </p>
      <Show when={res().result.report}>
        {(rep) => (
          <div data-testid="ralph-report">
            <p>{rep().summary}</p>
            <Show when={rep().evidence.length > 0}>
              <ul>
                <For each={rep().evidence}>{(item) => <li>{item}</li>}</For>
              </ul>
            </Show>
          </div>
        )}
      </Show>
      <Show when={res().result.status === 'running'}>
        <button
          type="button"
          disabled={stopping()}
          aria-label={props.host.ui.t('aria_stop_ralph')}
          onClick={onStop}
        >
          {props.host.ui.t('ui_stop')}
        </button>
      </Show>
    </section>
  );
}

export function SettingsPage(props: ComponentProps) {
  const maxRounds = () =>
    Number(props.host.settings.get<number>('max-rounds') ?? 64);
  const valid = () => isValidMaxRounds(maxRounds());

  return (
    <section
      data-testid="ralph-settings-page"
      aria-label={props.host.ui.t('aria_settings_page')}
    >
      <h2>{props.host.ui.t('panel_settings')}</h2>
      <p>{props.host.ui.t('help_overview')}</p>
      <dl>
        <dt>{props.host.ui.t('setting_max-rounds_label')}</dt>
        <dd>{String(maxRounds())}</dd>
      </dl>
      <Show when={!valid()}>
        <p role="alert">{props.host.ui.t('diag_max_rounds_invalid')}</p>
      </Show>
    </section>
  );
}
