// SolidJS UI contributions for `rox.ext-catalog-sources` (D16).
// Deliberately renders ONLY curator drafts — never exposes an install or publish button.
import type { ComponentProps } from '@macro-inc/extension-sdk';
import { createResource, For, type JSX, Show } from 'solid-js';
import {
  type CatalogSourceConfig,
  isValidHttpsSourceUrl,
  loadCuratorDrafts,
} from './model';

export function CuratorDraftsPanel(props: ComponentProps): JSX.Element {
  const [drafts] = createResource(() => loadCuratorDrafts(props.host));
  return (
    <div class="flex flex-col gap-2 text-xs" data-testid="curator-drafts-panel">
      <h3 class="font-medium">{props.host.ui.t('panel_drafts')}</h3>
      <Show
        when={(drafts()?.length ?? 0) > 0}
        fallback={
          <p class="text-ink-muted">{props.host.ui.t('ui_no_drafts')}</p>
        }
      >
        <ul class="flex flex-col gap-2">
          <For each={drafts()}>
            {(draft) => (
              <li
                class="rounded border border-edge p-2"
                data-testid={`draft-row-${draft.packageId}`}
              >
                <div class="flex items-center justify-between gap-2">
                  <span class="font-medium">{draft.title}</span>
                  <span class="text-ink-muted" data-testid="draft-status-badge">
                    {props.host.ui.t('ui_draft_badge')}
                  </span>
                </div>
                <div class="text-ink-muted">
                  {draft.packageId}@{draft.version}
                </div>
                <div class="text-ink-muted">
                  {props.host.ui.t('ui_source_hash', {
                    hash: draft.contentSha256,
                  })}
                </div>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </div>
  );
}

export function SourcesSettingsPage(props: ComponentProps): JSX.Element {
  const sources = () =>
    (props.host.settings.get('sources') as unknown as CatalogSourceConfig[]) ??
    [];
  const hasInvalidUrl = () =>
    sources().some((s) => !isValidHttpsSourceUrl(s.url));
  return (
    <div
      class="flex flex-col gap-2 text-sm"
      data-testid="catalog-sources-settings"
    >
      <h3 class="font-medium">{props.host.ui.t('panel_settings')}</h3>
      <p class="text-xs text-ink-muted">
        {props.host.ui.t('setting_sources_help')}
      </p>
      <Show when={hasInvalidUrl()}>
        <p class="text-xs text-danger" data-testid="invalid-source-url">
          {props.host.ui.t('diag_invalid_source_url')}
        </p>
      </Show>
    </div>
  );
}
