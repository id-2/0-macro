// SolidJS views for `rox.russian-glossary` (B17).
// Renders original text and Russian explanation side by side on one card.
import type { ChatCardProps, ComponentProps } from '@macro-inc/extension-sdk';
import { For, Show } from 'solid-js';
import { BUNDLED_GLOSSARY, type LookupResult } from './dictionary';

export function CompareCard(props: ChatCardProps<LookupResult>) {
  const showOriginalFirst = () =>
    props.host.settings.get<boolean>('show-original-first') ?? false;
  const result = () => props.result;

  const originalBlock = () => (
    <div data-column="original">
      <small>{props.host.ui.t('ui_original_label')}</small>
      <p data-original-text>{result()?.original ?? ''}</p>
    </div>
  );

  const russianBlock = () => (
    <div data-column="russian">
      <small>{props.host.ui.t('ui_russian_label')}</small>
      <Show
        when={result()?.russian}
        fallback={
          <p data-no-translation>{props.host.ui.t('ui_no_translation')}</p>
        }
      >
        {(ru) => <p data-russian-text>{ru()}</p>}
      </Show>
    </div>
  );

  return (
    <article
      data-ext-card="rox.russian-glossary/compare-card"
      data-call-id={props.callId}
    >
      <Show
        when={showOriginalFirst()}
        fallback={
          <>
            {russianBlock()}
            {originalBlock()}
          </>
        }
      >
        {originalBlock()}
        {russianBlock()}
      </Show>
    </article>
  );
}

export function GlossaryPanel(props: ComponentProps) {
  return (
    <section data-ext-panel="rox.russian-glossary/glossary-panel">
      <h3>{props.host.ui.t('panel_glossary')}</h3>
      <p data-privacy-note>{props.host.ui.t('ui_privacy_note')}</p>
      <ul>
        <For each={BUNDLED_GLOSSARY}>
          {(entry) => (
            <li data-entry-key={`${entry.packageId}:${entry.stringKey}`}>
              <div data-original>{entry.original}</div>
              <div data-russian>{entry.russian}</div>
            </li>
          )}
        </For>
      </ul>
    </section>
  );
}

export function SettingsPage(props: ComponentProps) {
  return (
    <section data-ext-settings="rox.russian-glossary">
      <h3>{props.host.ui.t('panel_settings')}</h3>
      <p>
        {props.host.ui.t('setting_enabled_label')}:{' '}
        {String(props.host.settings.get('enabled'))}
      </p>
      <p>
        {props.host.ui.t('setting_show-original-first_label')}:{' '}
        {String(props.host.settings.get('show-original-first'))}
      </p>
      <p>{props.host.ui.t('ui_privacy_note')}</p>
    </section>
  );
}
