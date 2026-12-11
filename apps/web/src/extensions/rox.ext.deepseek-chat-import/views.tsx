// SolidJS views for `rox.ext.deepseek-chat-import` (D19).

import type { ComponentProps } from '@macro-inc/extension-sdk';
import { createResource, createSignal, Show } from 'solid-js';
import { loadLastRun, preflightArchive, readLimits } from './model';

export function ImportDialogPanel(props: ComponentProps) {
  const t = (key: string, values?: Record<string, string | number>) =>
    props.host.ui.t(key, values);
  const [workspaceId, setWorkspaceId] = createSignal(props.target?.id ?? '');
  const [errorKey, setErrorKey] = createSignal<string | null>(null);
  const [statusText, setStatusText] = createSignal<string | null>(null);
  const [lastRun] = createResource(() => loadLastRun(props.host));

  const onFileSelected = async (event: Event) => {
    setErrorKey(null);
    setStatusText(null);
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    if (!workspaceId().trim()) {
      setErrorKey('error_target_not_found');
      return;
    }
    const bytes = new Uint8Array(await file.arrayBuffer());
    const checked = preflightArchive(props.host, bytes);
    if (!checked.ok) {
      const map: Record<string, string> = {
        'deepseek-import/too-large': 'error_too_large',
        'deepseek-import/unsafe-path': 'error_unsafe_path',
        'deepseek-import/duplicate-entry': 'error_unreadable_archive',
        'deepseek-import/unreadable-archive': 'error_unreadable_archive',
      };
      setErrorKey(map[checked.code] ?? 'error_unreadable_archive');
      return;
    }
    setStatusText(
      t('dialog_progress', { done: 0, total: checked.entryNames.length })
    );
  };

  return (
    <section data-extension="rox.ext.deepseek-chat-import">
      <h2>{t('panel_import_title')}</h2>
      <p>{t('card_description')}</p>

      <label>
        {t('dialog_target')}
        <input
          type="text"
          aria-label={t('dialog_target')}
          value={workspaceId()}
          onInput={(e) => setWorkspaceId(e.currentTarget.value)}
        />
      </label>

      <label>
        {t('dialog_file')}
        <input
          type="file"
          accept=".zip,application/zip"
          aria-label={t('dialog_file')}
          onChange={async (e) => {
            await onFileSelected(e);
          }}
        />
      </label>

      <Show when={errorKey()}>{(k) => <p role="alert">{t(k())}</p>}</Show>
      <Show when={statusText()}>{(msg) => <p role="status">{msg()}</p>}</Show>
      <Show when={lastRun()}>
        {(run) => (
          <p>
            {t('dialog_result', {
              imported: run().imported,
              existing: run().alreadyImported,
              skipped: run().skipped,
            })}
          </p>
        )}
      </Show>
    </section>
  );
}

export function ImportSettingsPage(props: ComponentProps) {
  const t = (key: string) => props.host.ui.t(key);
  const limits = () => readLimits(props.host);

  return (
    <section data-extension="rox.ext.deepseek-chat-import">
      <h2>{t('page_settings_title')}</h2>
      <p>{t('help_overview')}</p>
      <dl>
        <dt>{t('setting_max_upload_bytes_label')}</dt>
        <dd>{limits().maxUploadBytes}</dd>
        <dt>{t('setting_max_entry_bytes_label')}</dt>
        <dd>{limits().maxEntryBytes}</dd>
        <dt>{t('setting_max_zip_entries_label')}</dt>
        <dd>{limits().maxZipEntries}</dd>
      </dl>
    </section>
  );
}
