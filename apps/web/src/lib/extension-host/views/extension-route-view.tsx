import { useParams } from '@app/lib/split-router';
import {
  usePageViewTracking,
  withAuth,
} from '@components/app/split-layout/split-router/app-route-shell';
import { SplitPanel } from '@components/app/split-panel';
import { ExtensionViewPane } from './extension-view-pane';

/**
 * `/ext/:extensionId/:viewId`: one package view (a `panel` contribution with
 * placement `rail` or `split`) as a page. Closed to agents in v0.1 (lead
 * decision 15): the route has no `OPEN_TO_AGENTS`. A disabled package, an
 * unknown view and a side-panel contribution all show the "off" state.
 */
export const ExtensionRouteView = withAuth(() => {
  usePageViewTracking('extension-view');
  const params = useParams<{ extensionId?: string; viewId?: string }>();
  return (
    <SplitPanel.Root>
      <SplitPanel.Body>
        <ExtensionViewPane
          params={{
            extension: params.extensionId ?? '',
            view: params.viewId ?? '',
          }}
        />
      </SplitPanel.Body>
    </SplitPanel.Root>
  );
});
