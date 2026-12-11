import { t } from '@app/lib/i18n';
import { Show } from 'solid-js';
import { useExtensionHost } from '../context/extension-host-context';
import type { ComponentProps } from '../core/types';
import { RenderedContribution } from './rendered-contribution';

/** Params of the split component `extension-view` and of route `ext/:extensionId/:viewId`. */
export type ExtensionViewParams = { extension: string; view: string };

/**
 * The split component `extension-view` and the page of route
 * `ext/:extensionId/:viewId`: one `panel` with placement `rail` or `split`.
 * A restored layout or link of a disabled package lands on the "off" state;
 * the pane, layout and history stay. The component receives SDK
 * `ComponentProps` without a target.
 */
export function ExtensionViewPane(props: { params: ExtensionViewParams }) {
  const host = useExtensionHost();
  const key = () => `${props.params.extension}/${props.params.view}`;
  const row = () =>
    host.registries
      .rows('panel')
      .find(
        (r) => r.key === key() && r.contribution.placement !== 'side-panel'
      );
  return (
    <Show
      when={row()}
      keyed
      fallback={
        <div class="p-6 text-sm text-ink-muted" data-extension-off>
          {t('extensionHost.off')}
        </div>
      }
    >
      {(found) => (
        <RenderedContribution<ComponentProps>
          host={host}
          contributionKey={found.key}
          props={{}}
        />
      )}
    </Show>
  );
}
