// SolidJS views for `rox.theme-check`.
import type { ComponentProps } from '@macro-inc/extension-sdk';
import { For, Show } from 'solid-js';
import { auditThemeContrast, type ThemeV3 } from './contrast';

export interface ThemeCheckPanelProps extends ComponentProps {
  readonly theme?: ThemeV3;
  readonly onClose?: () => void;
}

const FALLBACK_THEME: ThemeV3 = {
  id: 'rox-light-sample',
  name: 'Rox Light Sample',
  mode: 'light',
  tokens: {
    'surface-0': 'oklch(0.99 0.002 250)',
    'surface-1': 'oklch(0.95 0.005 250)',
    'content-0': 'oklch(0.2 0.01 250)',
    'content-1': 'oklch(0.32 0.01 250)',
    'content-muted': 'oklch(0.5 0.01 250)',
    accent: 'oklch(0.55 0.18 260)',
    'accent-fg': 'oklch(0.99 0 0)',
    input: 'oklch(0.98 0.002 250)',
    'input-fg': 'oklch(0.2 0.01 250)',
    message: 'oklch(0.94 0.01 250)',
    'message-fg': 'oklch(0.2 0.01 250)',
  },
};

export function ThemeCheckPanel(props: ThemeCheckPanelProps) {
  const threshold = () =>
    props.host.settings.get<string>('threshold') === 'aaa-70'
      ? 'aaa-70'
      : 'aa-45';
  const includeLarge = () =>
    props.host.settings.get<boolean>('include-large-text') ?? true;
  const theme = () => props.theme ?? FALLBACK_THEME;
  const audit = () => auditThemeContrast(theme(), threshold(), includeLarge());

  return (
    <section
      data-ext-panel="rox.theme-check/theme-check"
      data-theme-id={theme().id}
    >
      <header>
        <h3>
          {props.host.ui.t('panel_theme_check')}: {theme().name}
        </h3>
        <Show when={props.onClose}>
          {(close) => (
            <button
              type="button"
              data-action="close-preview"
              onClick={() => close()()}
            >
              {props.host.ui.t('ui_close_preview')}
            </button>
          )}
        </Show>
      </header>
      <div data-section="surfaces">
        <h4>{props.host.ui.t('ui_surfaces')}</h4>
        <div data-sample-surface="surface-0">{theme().tokens['surface-0']}</div>
        <div data-sample-surface="surface-1">{theme().tokens['surface-1']}</div>
      </div>
      <div data-section="problems">
        <h4>{props.host.ui.t('ui_problems')}</h4>
        <Show
          when={audit().problems.length > 0}
          fallback={<p data-status="ok">{props.host.ui.t('ui_no_problems')}</p>}
        >
          <ul>
            <For each={audit().problems}>
              {(p) => (
                <li
                  data-problem-pair={p.pairId}
                  data-ratio={p.ratio ?? 'unparsed'}
                >
                  <strong>{p.pairId}</strong> —{' '}
                  {p.ratio === null
                    ? props.host.ui.t('error_color_unparsed')
                    : props.host.ui.t('ui_low_contrast', {
                        ratio: p.ratio,
                        threshold: p.required,
                      })}
                </li>
              )}
            </For>
          </ul>
        </Show>
      </div>
      <table data-section="token-sheet">
        <caption class="sr-only">{props.host.ui.t('ui_token_sheet')}</caption>
        <thead>
          <tr>
            <th scope="col">{props.host.ui.t('ui_surfaces')}</th>
            <th scope="col">{props.host.ui.t('ui_token_sheet')}</th>
            <th scope="col">{props.host.ui.t('setting_threshold_label')}</th>
          </tr>
        </thead>
        <tbody>
          <For each={audit().results}>
            {(row) => (
              <tr data-pair={row.pairId} data-pass={String(row.pass)}>
                <td>{row.pairId}</td>
                <td>{row.ratio ?? '-'}</td>
                <td>{row.required}</td>
              </tr>
            )}
          </For>
        </tbody>
      </table>
    </section>
  );
}

export function SettingsPage(props: ComponentProps) {
  return (
    <section data-ext-settings="rox.theme-check">
      <h3>{props.host.ui.t('panel_settings')}</h3>
      <p>
        {props.host.ui.t('setting_threshold_label')}:{' '}
        {String(props.host.settings.get('threshold'))}
      </p>
      <p>
        {props.host.ui.t('setting_apply-preview-to-app_label')}:{' '}
        {String(props.host.settings.get('apply-preview-to-app'))}
      </p>
    </section>
  );
}
