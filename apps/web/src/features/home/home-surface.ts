import { globalSplitManager } from '@app/signal/splitLayout';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { getPlatform } from '@core/util/platform';
import { useConnectors } from '@queries/connectors/connectors';
import type { HomeSurfaceReport } from '@service-auth/generated/schemas';
import { match } from 'ts-pattern';
import { workspaceNames } from './core/surface-report';
import {
  createSurfaceTracker,
  type HomeSurfaceTracker,
} from './primitives/surface-tracker';
import { reportHomeSurface } from './queries/home-widgets';
import { useWidgetSetup } from './widget-setup';

const homeSurface = (): HomeSurfaceReport['surface'] =>
  match(getPlatform())
    .with('desktop', () => 'desktop' as const)
    .with('ios', 'android', () => 'phone' as const)
    .with('web', () => (isTouchDevice() ? 'phone' : 'browser'))
    .exhaustive();

/** The kinds of view open now. A shell view's kind is its name. */
const openViews = () =>
  (globalSplitManager()?.splits() ?? []).map(({ content }) =>
    content.type === 'component' ? content.id : content.type
  );

/** Reports Home on this device, within what the person lets be remembered. */
export function useHomeSurfaceTracker(): HomeSurfaceTracker {
  const setup = useWidgetSetup();
  // Settings that could not be read say nothing about the person's choice.
  const tracking = () =>
    setup.unavailable() ? undefined : setup.settings()?.tracking;
  const connectors = useConnectors({
    enabled: () => tracking()?.workspace ?? false,
    background: true,
  });
  return createSurfaceTracker({
    surface: homeSurface(),
    tracking,
    workspace: () => workspaceNames(openViews(), connectors.connectedApps()),
    send: reportHomeSurface,
  });
}
