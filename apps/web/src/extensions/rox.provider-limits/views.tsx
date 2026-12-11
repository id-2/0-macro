// SolidJS UI contributions for `rox.provider-limits` (B10).
import type { ComponentProps } from '@macro-inc/extension-sdk';
import { createResource, For, type JSX, Show } from 'solid-js';
import {
  isValidSecretRef,
  loadReadings,
  type ProviderReading,
  pickDisplayWindow,
  type WindowKind,
} from './model';

function ProviderRow(props: {
  host: ComponentProps['host'];
  reading: ProviderReading;
  windowKind: WindowKind;
}): JSX.Element {
  const win = () => pickDisplayWindow(props.reading, props.windowKind);
  const remaining = () => win()?.remainingPercent ?? null;
  const updatedText = () =>
    props.reading.lastUpdatedAt ?? props.host.ui.t('value_never');

  return (
    <li
      class="flex flex-col gap-0.5 rounded border border-edge p-2 text-xs"
      data-testid={`provider-row-${props.reading.provider}`}
      data-level={props.reading.level}
    >
      <div class="flex items-center justify-between gap-2">
        <span class="font-medium">{props.reading.provider}</span>
        <span data-testid={`provider-remaining-${props.reading.provider}`}>
          {remaining() === null
            ? props.host.ui.t('value_unknown')
            : props.host.ui.t('value_left', { percent: remaining() as number })}
        </span>
      </div>
      <div class="flex flex-wrap items-center gap-2 text-ink-muted">
        <span data-testid={`provider-source-${props.reading.provider}`}>
          {props.host.ui.t('value_source', { source: props.reading.source })}
        </span>
        <Show when={win()?.resetsAt}>
          {(resets) => (
            <span data-testid={`provider-reset-${props.reading.provider}`}>
              {props.host.ui.t('value_resets', { time: resets() })}
            </span>
          )}
        </Show>
        <span data-testid={`provider-updated-${props.reading.provider}`}>
          {props.host.ui.t('value_last_update', { time: updatedText() })}
        </span>
      </div>
      <Show when={props.reading.errorCode}>
        {(code) => (
          <p
            class="text-danger"
            data-testid={`provider-error-${props.reading.provider}`}
          >
            {props.host.ui.t(code())}
          </p>
        )}
      </Show>
    </li>
  );
}

export function LimitsPanel(props: ComponentProps): JSX.Element {
  const [readings] = createResource(() => loadReadings(props.host));
  const preferredWindow = () =>
    (props.host.settings.get<string>('compact-window') as WindowKind) ??
    'weekly';

  return (
    <div class="flex flex-col gap-2" data-testid="provider-limits-panel">
      <Show
        when={(readings()?.length ?? 0) > 0}
        fallback={
          <p class="text-xs text-ink-muted">
            {props.host.ui.t('ui_no_providers')}
          </p>
        }
      >
        <ul class="flex flex-col gap-2">
          <For each={readings()}>
            {(reading) => (
              <ProviderRow
                host={props.host}
                reading={reading}
                windowKind={preferredWindow()}
              />
            )}
          </For>
        </ul>
      </Show>
    </div>
  );
}

export function SettingsPage(props: ComponentProps): JSX.Element {
  const refVal = () =>
    String(props.host.settings.get('deepseek-secret-ref') ?? '');
  return (
    <div
      class="flex flex-col gap-2 text-sm"
      data-testid="provider-limits-settings"
    >
      <h3 class="font-medium">{props.host.ui.t('panel_settings')}</h3>
      <p class="text-xs text-ink-muted">
        {props.host.ui.t('setting_deepseek_ref_help')}
      </p>
      <Show when={!isValidSecretRef(refVal())}>
        <p class="text-xs text-danger" data-testid="invalid-secret-ref-warning">
          {props.host.ui.t('diag_raw_secret_rejected')}
        </p>
      </Show>
    </div>
  );
}
