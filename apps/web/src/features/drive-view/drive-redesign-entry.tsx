import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { createMemo, type JSX, type ParentProps, Show } from 'solid-js';
import { useDriveView } from './context/drive-context';
import { driveLocationBreadcrumbs } from './core/breadcrumbs';
import { useDriveDetailNavigation } from './drive-detail-navigation';
import { DriveBreadcrumbs } from './views/drive-breadcrumbs';
import { DriveRedesignMobileWorkspace } from './views/mobile/drive-redesign-mobile';
import { DriveRedesignWorkspace } from './views/redesign/drive-redesign-workspace';

/**
 * The breadcrumb root of the touch workspace. An open item adds its own
 * breadcrumb and fails to render without a root around it.
 */
function TouchBreadcrumbs(props: ParentProps) {
  const { state, sidebar } = useDriveView();
  const navigation = useDriveDetailNavigation();
  const entries = createMemo(() =>
    navigation.showsLocation()
      ? driveLocationBreadcrumbs(state.value().location, sidebar.folders())
      : []
  );
  return (
    <DriveBreadcrumbs entries={entries()}>{props.children}</DriveBreadcrumbs>
  );
}

/**
 * Single device composition entry for the redesigned Drive workspace (FE-70).
 * Desktop renders the multi-view desktop workspace; touch renders the
 * dedicated touch-first workspace.
 */
export function DriveRedesignEntry(props: { tour?: JSX.Element }) {
  return (
    <Show
      when={isTouchDevice()}
      fallback={<DriveRedesignWorkspace tour={props.tour} />}
    >
      <TouchBreadcrumbs>
        <DriveRedesignMobileWorkspace tour={props.tour} />
      </TouchBreadcrumbs>
    </Show>
  );
}
