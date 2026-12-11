import { SidePanel } from '@components/app/side-panel/SidePanel';
import { For } from 'solid-js';
import { useOptionalExtensionHost } from '../context/extension-host-context';
import type { ComponentProps, ObjectType } from '../core/types';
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
  return (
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
  );
}
