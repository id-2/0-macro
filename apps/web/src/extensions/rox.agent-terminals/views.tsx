import type { ComponentProps } from '@macro-inc/extension-sdk';
import { createSignal, For, Show } from 'solid-js';
import type { TerminalTabRecord } from './model';

export interface TerminalTabsPanelProps extends ComponentProps {
  readonly terminals?: readonly TerminalTabRecord[];
  readonly onTakeOver?: (terminalId: string) => void;
  readonly onStop?: (terminalId: string) => void;
}

export function TerminalTabsPanel(props: TerminalTabsPanelProps) {
  const [selectedId, setSelectedId] = createSignal<string | null>(
    props.terminals?.[0]?.terminalId ?? null
  );
  const visibleTerminals = () =>
    (props.terminals ?? []).filter(
      (t) => t.profileId === props.host.context.profileId
    );
  const current = () =>
    visibleTerminals().find((t) => t.terminalId === selectedId()) ??
    visibleTerminals()[0] ??
    null;

  return (
    <section aria-label={props.host.ui.t('panel_terminals')}>
      <header>
        <h3>{props.host.ui.t('panel_terminals')}</h3>
        <p>{props.host.ui.t('help_passwords')}</p>
      </header>
      <div role="tablist" aria-label={props.host.ui.t('panel_terminals')}>
        <For each={visibleTerminals()}>
          {(tab) => (
            <button
              type="button"
              role="tab"
              aria-selected={tab.terminalId === current()?.terminalId}
              onClick={() => setSelectedId(tab.terminalId)}
            >
              {tab.name}
            </button>
          )}
        </For>
      </div>
      <Show
        when={current()}
        fallback={<p>{props.host.ui.t('state_no_terminals')}</p>}
      >
        {(tab) => (
          <div>
            <div>
              <span>
                {tab().controller === 'user'
                  ? props.host.ui.t('badge_user_control')
                  : props.host.ui.t('badge_agent_control')}
              </span>
              <button
                type="button"
                disabled={
                  tab().status !== 'running' || tab().controller === 'user'
                }
                onClick={() => props.onTakeOver?.(tab().terminalId)}
              >
                {props.host.ui.t('action_take_over')}
              </button>
              <button
                type="button"
                disabled={tab().status !== 'running'}
                onClick={() => props.onStop?.(tab().terminalId)}
              >
                {props.host.ui.t('action_stop')}
              </button>
            </div>
            <pre aria-label={props.host.ui.t('label_terminal_output')}>
              {tab().lines.join('\n')}
            </pre>
          </div>
        )}
      </Show>
    </section>
  );
}

export function AgentTerminalsSettingsPage(props: ComponentProps) {
  return (
    <section aria-label={props.host.ui.t('panel_settings')}>
      <h3>{props.host.ui.t('panel_settings')}</h3>
      <dl>
        <dt>{props.host.ui.t('setting_max-agent-terminals_label')}</dt>
        <dd>
          {String(props.host.settings.get<number>('max-agent-terminals'))}
        </dd>
        <dt>{props.host.ui.t('setting_cols_label')}</dt>
        <dd>{String(props.host.settings.get<number>('cols'))}</dd>
        <dt>{props.host.ui.t('setting_rows_label')}</dt>
        <dd>{String(props.host.settings.get<number>('rows'))}</dd>
      </dl>
    </section>
  );
}
