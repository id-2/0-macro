import { t } from '@app/lib/i18n';
import { SidePanel } from '@components/app/side-panel/SidePanel';
import { For, Show } from 'solid-js';
import { useOptionalExtensionHost } from '../context/extension-host-context';
import type { ComponentProps, ObjectType } from '../core/types';
import { AdditiveSlot } from './extension-slot';
import { RenderedContribution } from './rendered-contribution';

/** The object a side panel shows; the host fills the SDK `ObjectRef` from it. */
export type SidePanelObject = { type: ObjectType; id: string; title?: string };

/** Order base so package sections render after the built-in ones. */
const EXTENSION_SECTION_ORDER = 1000;

/**
 * Host hook for side-panel `panel` contributions. Each row registers through
 * the existing `SidePanel.Section` (`register` on mount, `unregister` on
 * cleanup), so a disabled package's section leaves with its registry row. The
 * component receives SDK `ComponentProps` with `target` set to the object.
 */
export function ExtensionSidePanelSections(props: { object: SidePanelObject }) {
  const host = useOptionalExtensionHost();
  const rows = () => host?.sidePanelsFor(props.object.type) ?? [];
  const target = () => ({
    type: props.object.type,
    id: props.object.id,
    title: props.object.title ?? '',
  });
  const inspectorRows = () =>
    host?.slots.rowsFor('pane-inspector-section', props.object.type) ?? [];
  return (
    <>
      <Show when={inspectorRows().length > 0}>
        <SidePanel.Section
          id="ext:pane-inspector-section"
          title={t('extensionHost.inspectorSection')}
          order={EXTENSION_SECTION_ORDER - 1}
          render={(renderSection) =>
            renderSection(() => (
              <AdditiveSlot
                slot="pane-inspector-section"
                objectType={props.object.type}
                props={{ target: target() }}
              />
            ))
          }
        />
      </Show>
      <For each={rows()}>
        {(row, index) => (
          <SidePanel.Section
            id={`ext:${row.key}`}
            title={host?.translate(row.key, row.contribution.titleKey) ?? ''}
            order={EXTENSION_SECTION_ORDER + index()}
            render={(renderSection) =>
              host
                ? renderSection(() => (
                    <RenderedContribution<ComponentProps>
                      host={host}
                      contributionKey={row.key}
                      props={{ target: target() }}
                    />
                  ))
                : null
            }
          />
        )}
      </For>
    </>
  );
}
