import {
  CollectionPanes,
  useViewTabHotkeys,
  ViewShell,
} from '@app/components/view-shell';
import { MobileListLayout } from '@app/components/view-shell/MobileListLayout';
import { runCreateAction } from '@app/features/command/Launcher';
import {
  type DatabaseTemplate,
  DatabaseTemplatesStrip,
} from '@app/features/database/components/DatabaseTemplatesStrip';
import { FolderDropZone } from '@app/features/next-soup/actions';
import { SplitRouter } from '@app/lib/split-router';
import { useSplitPanelOrThrow } from '@components/app/split-layout/layoutUtils';
import { SplitPanel } from '@components/app/split-panel';
import {
  enableRoxOverhaulDrive,
  isFeatureEnabled,
} from '@core/constant/featureFlags';
import SpinnerIcon from '@icon/system/regular/spinner.svg';
import { createMemo, createSignal, type JSX, Show, Suspense } from 'solid-js';
import { DrivePinnedFoldersBar } from '../components/DrivePinnedFoldersBar';
import { DriveQuickActionsBar } from '../components/DriveQuickActionsBar';
import { DriveFileDropzone } from '../components/drive-file-dropzone';
import { useDriveView } from '../context/drive-context';
import { driveLocationBreadcrumbs } from '../core/breadcrumbs';
import { driveCreateDestinationLabel } from '../core/location-label';
import { DRIVE_TABS } from '../core/types';
import { useDriveDetailNavigation } from '../drive-detail-navigation';
import { DriveBreadcrumbs } from './drive-breadcrumbs';
import {
  DriveFolderHierarchy,
  DriveFolderPath,
  useDriveFolderHierarchyVisible,
} from './drive-folder-hierarchy';
import { DriveHeader } from './drive-header';
import { DriveList } from './drive-list';
import { DriveMobileControls } from './drive-mobile-controls';
import { DriveSidebar } from './drive-sidebar';

export function DriveLoading() {
  return (
    <div class="grid size-full place-items-center text-ink-muted">
      <SpinnerIcon
        aria-hidden={false}
        aria-label="Loading files"
        class="size-5 animate-spin"
      />
    </div>
  );
}

function DriveBrowser() {
  const folderHierarchy = useDriveFolderHierarchyVisible();

  return (
    <Show when={folderHierarchy()} fallback={<DriveList />}>
      <DriveFolderHierarchy />
    </Show>
  );
}

function DriveOverhaulHeader() {
  const { state, sidebar, actions } = useDriveView();
  const [templatesOpen, setTemplatesOpen] = createSignal(false);

  const destination = () =>
    driveCreateDestinationLabel(state.projectId(), sidebar.folders());

  const createDocument = () => {
    runCreateAction('md', {
      projectId: state.projectId(),
      source: 'drive',
      destination: destination(),
      openCreated: actions.openCreated,
    });
  };

  const createDatabase = () => {
    runCreateAction('database', {
      projectId: undefined,
      source: 'drive',
      destination: 'Drive',
      openCreated: actions.openCreated,
    });
  };

  const handleSelectTemplate = (_template: DatabaseTemplate) => {
    setTemplatesOpen(false);
    createDatabase();
  };

  return (
    <div class="flex flex-col gap-3 px-4 pt-3 pb-1">
      <DriveQuickActionsBar
        onCreate={createDocument}
        onUpload={actions.uploadFiles}
        onNewBase={createDatabase}
        onTemplates={() => setTemplatesOpen((open) => !open)}
      />
      <Show when={templatesOpen()}>
        <DatabaseTemplatesStrip
          onSelectTemplate={handleSelectTemplate}
          bases={sidebar.databases().map((db) => ({
            id: db.id,
            name: db.name,
          }))}
          onOpenBase={(id) => {
            const db = sidebar.databases().find((item) => item.id === id);
            if (db) actions.openEntity(db);
          }}
        />
      </Show>
      <DrivePinnedFoldersBar
        folders={sidebar.folders()}
        activeFolderId={state.projectId()}
        onSelectFolder={state.selectFolder}
      />
    </div>
  );
}

export function DriveWorkspace(props: { tour?: JSX.Element }) {
  const { state, sidebar, actions } = useDriveView();

  const navigation = useDriveDetailNavigation();

  const breadcrumbs = createMemo(() =>
    navigation.showsLocation()
      ? driveLocationBreadcrumbs(state.value().location, sidebar.folders())
      : []
  );

  const panel = useSplitPanelOrThrow();

  useViewTabHotkeys({
    scopeId: panel.splitHotkeyScope,
    enabled: panel.isPanelActive,

    ids: () => DRIVE_TABS.map((tab) => tab.id),

    activeId: () => {
      const location = state.value().location;

      return location.kind === 'tab' ? location.tab : 'owned';
    },

    setActiveId: state.selectTab,
  });

  return (
    <DriveBreadcrumbs entries={breadcrumbs()}>
      <SplitPanel.Root>
        <SplitPanel.Body>
          <ViewShell.Root
            contentLayout="collection"
            asidePreferenceKey="documents"
            resizable
            aside={{ preserveDuringResize: false }}
            main={{ preferredWidth: 640 }}
          >
            <ViewShell.Aside>
              <DriveSidebar />
            </ViewShell.Aside>
            <CollectionPanes
              hasDetail={!!navigation.active() || !!navigation.activeCallId()}
              list={
                <MobileListLayout
                  header={
                    <div class="flex min-w-0 flex-col gap-1">
                      <DriveMobileControls />
                      <DriveFolderPath />
                    </div>
                  }
                >
                  <DriveHeader />
                  {props.tour}
                  <Show when={isFeatureEnabled(enableRoxOverhaulDrive)}>
                    <DriveOverhaulHeader />
                  </Show>
                  <ViewShell.Content>
                    <Suspense fallback={<DriveLoading />}>
                      <FolderDropZone folderId={state.projectId()}>
                        <DriveFileDropzone onDrop={actions.dropFiles}>
                          <DriveBrowser />
                        </DriveFileDropzone>
                      </FolderDropZone>
                    </Suspense>
                  </ViewShell.Content>
                </MobileListLayout>
              }
            >
              <Suspense fallback={<DriveLoading />}>
                <SplitRouter.Outlet />
              </Suspense>
            </CollectionPanes>
          </ViewShell.Root>
        </SplitPanel.Body>
      </SplitPanel.Root>
    </DriveBreadcrumbs>
  );
}
