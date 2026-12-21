import { useFeatureFlag } from '@app/lib/analytics/posthog';
import { enableExtensionSurfacesV2 } from '@core/constant/featureFlags';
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
  const surfacesFlag = useFeatureFlag(enableExtensionSurfacesV2);
  const screen = createExtensionsScreen(
    useExtensions(),
    props.location,
    props.host,
    () => surfacesFlag().enabled
  );
  return (
    <Show
      // ast-grep-ignore: tsx-no-device-composition -- FE-70 view entry: single device switch between desktop ExtensionsView and MobileExtensionsView.
      when={isTouchDevice()}
      fallback={<ExtensionsView screen={screen} />}
    >
      <MobileExtensionsView screen={screen} />
    </Show>
  );
}
