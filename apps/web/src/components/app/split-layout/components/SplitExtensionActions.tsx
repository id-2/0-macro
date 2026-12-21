import { AdditiveSlot } from '@app/lib/extension-host/views/extension-slot';
import { NonDocumentBlockTypes } from '@core/block';
import type { ObjectRef } from '@rox-one/extension-sdk';
import { Show, useContext } from 'solid-js';
import { match } from 'ts-pattern';
import { SplitPanelContext } from '../context';
import type { SplitContent } from '../layoutManager';

/** The workspace object a split shows, when it shows one. */
export function splitObjectRef(content: {
  type: SplitContent['type'];
  id: string;
}): ObjectRef | undefined {
  const type = match(content.type as string)
    .returnType<ObjectRef['type'] | undefined>()
    .with('channel', () => 'channel')
    .with('project', () => 'project')
    .with('email', () => 'email-thread')
    .with('agent', () => 'agent-session')
    .with('task', () => 'task')
    .with('component', 'unknown', () => undefined)
    .otherwise((type) =>
      (NonDocumentBlockTypes as string[]).includes(type)
        ? undefined
        : 'document'
    );
  return type ? { type, id: content.id, title: '' } : undefined;
}

/** `object-header-badge` contributions beside the split object's title. */
export function SplitExtensionHeaderBadge() {
  const panel = useContext(SplitPanelContext);
  const target = () =>
    panel ? splitObjectRef(panel.handle.content()) : undefined;
  return (
    <Show when={target()} keyed>
      {(object) => (
        <AdditiveSlot
          slot="object-header-badge"
          objectType={object.type}
          props={{ target: object }}
        />
      )}
    </Show>
  );
}

/** `pane-header-action` buttons of extensions, beside the split's own actions. */
export function SplitExtensionActions() {
  const panel = useContext(SplitPanelContext);
  const target = () =>
    panel ? splitObjectRef(panel.handle.content()) : undefined;
  return (
    <Show when={target()} keyed>
      {(object) => (
        <AdditiveSlot
          slot="pane-header-action"
          objectType={object.type}
          props={{ target: object }}
        />
      )}
    </Show>
  );
}
