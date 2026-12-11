// SolidJS UI contributions for `rox.office-readonly` (D23).
// Enforces `canEdit = false`, blocks keyboard/paste/drop edits, and renders fallback banner when active.
import type { ComponentProps } from '@macro-inc/extension-sdk';
import { createResource, type JSX, Show } from 'solid-js';
import { loadPreviewState } from './model';

export function OfficeViewerPanel(props: ComponentProps): JSX.Element {
  const docId = () => props.target?.id;
  const [preview] = createResource(docId, (id) =>
    loadPreviewState(props.host, id)
  );

  const blockEdit = (event: Event) => {
    event.preventDefault();
    event.stopPropagation();
  };

  return (
    <div
      class="flex flex-col gap-2 text-xs"
      data-testid="office-readonly-viewer"
      data-can-edit="false"
      data-sync-session="none"
      onBeforeInput={blockEdit}
      onPaste={blockEdit}
      onDrop={blockEdit}
    >
      <Show
        when={preview()}
        fallback={
          <p class="text-ink-muted">{props.host.ui.t('ui_no_document')}</p>
        }
      >
        {(p) => (
          <>
            <div class="flex items-center justify-between gap-2">
              <span class="font-medium" data-testid="office-filename">
                {p().filename}
              </span>
              <span
                class="rounded border border-edge px-1.5 py-0.5"
                data-testid="office-readonly-badge"
              >
                {props.host.ui.t('badge_readonly')}
              </span>
            </div>
            <div data-testid="office-strategy">{p().strategy}</div>
            <div class="text-ink-muted" data-testid="office-hash">
              {props.host.ui.t('ui_source_hash', { hash: p().sourceSha256 })}
            </div>
            <Show when={p().fallbackReason}>
              {(reason) => (
                <p class="text-warning" data-testid="office-fallback-banner">
                  {props.host.ui.t('ui_fallback_banner', {
                    mode: p().strategy,
                    reason: props.host.ui.t(reason()),
                  })}
                </p>
              )}
            </Show>
          </>
        )}
      </Show>
    </div>
  );
}

export function OfficeSettingsPage(props: ComponentProps): JSX.Element {
  const defaultOpen = () =>
    String(props.host.settings.get('default-open') ?? 'read-only');
  const fallback = () =>
    String(props.host.settings.get('fallback-mode') ?? 'pdf');
  return (
    <div
      class="flex flex-col gap-2 text-sm"
      data-testid="office-readonly-settings"
    >
      <h3 class="font-medium">{props.host.ui.t('panel_settings')}</h3>
      <div class="text-xs">
        {props.host.ui.t('setting_default_open_label')}: {defaultOpen()}
      </div>
      <div class="text-xs text-ink-muted">
        {props.host.ui.t('setting_fallback_label')}: {fallback()}
      </div>
    </div>
  );
}
