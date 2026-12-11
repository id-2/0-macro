import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { Show } from 'solid-js';
import { useExtensions } from './context/extensions-context';
import {
  createExtensionsScreen,
  type ExtensionsHost,
  type ExtensionsLocation,
} from './primitives/screen';
import { ExtensionsView } from './views/extensions-view';
import { MobileExtensionsView } from './views/mobile/extensions-view';

/**
 * The surface's entry: shared state above the one device switch (FE-70).
 * A flip between desktop and touch loses nothing the person would miss.
 */
export function ExtensionsRoot(props: {
  location: ExtensionsLocation;
  host: ExtensionsHost;
}) {
  const screen = createExtensionsScreen(
    useExtensions(),
    props.location,
    props.host
  );
  return (
    <Show when={isTouchDevice()} fallback={<ExtensionsView screen={screen} />}>
      <MobileExtensionsView screen={screen} />
    </Show>
  );
}
