/** Settings page: lists delegation presets. Editing uses the host's JSON setting editor. */
import type { ComponentProps } from '@macro-inc/extension-sdk';
import { For, Show } from 'solid-js';
import { presetsOf } from '../core/delegate';

export function PresetsPage(props: ComponentProps) {
  const t = (key: string) => props.host.ui.t(key);
  const presets = () => presetsOf(props.host);
  return (
    <section aria-label={t('panel_presets')}>
      <p>{t('setting_delegation_presets_help')}</p>
      <Show when={presets().length > 0} fallback={<p>{t('presets_empty')}</p>}>
        <ul>
          <For each={presets()}>{(preset) => <li>{preset.name}</li>}</For>
        </ul>
      </Show>
    </section>
  );
}
