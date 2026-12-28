import { CollectionPanes, ViewShell } from '@app/components/view-shell';
import { MobileListLayout } from '@app/components/view-shell/MobileListLayout';
import { runCreateAction } from '@app/features/command/Launcher';
import {
  type DatabaseTemplate,
  DatabaseTemplatesStrip,
} from '@app/features/database/components/DatabaseTemplatesStrip';
import { FolderDropZone } from '@app/features/next-soup/actions';
import { SplitRouter } from '@app/lib/split-router';
import { SplitPanel } from '@components/app/split-panel';
import {
  enableRoxOverhaulDrive,
  isFeatureEnabled,
} from '@core/constant/featureFlags';
import { fireAndForget } from '@core/util/fireAndForget';
import { createMemo, createSignal, type JSX, Show, Suspense } from 'solid-js';
import { DrivePinnedFoldersBar } from '../components/DrivePinnedFoldersBar';
import { DriveQuickActionsBar } from '../components/DriveQuickActionsBar';
import { DriveFileDropzone } from '../components/drive-file-dropzone';
import { DriveDetailSkeleton } from '../components/file-detail-skeleton';
import { DriveContentSkeleton } from '../components/redesign/drive-empty-state';
import { useDriveView } from '../context/drive-context';
import { driveLocationBreadcrumbs } from '../core/breadcrumbs';
import { driveCreateDestinationLabel } from '../core/location-label';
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

function DriveBrowser() {
  const folderHierarchy = useDriveFolderHierarchyVisible();

  return (
    <Show when={folderHierarchy()} fallback={<DriveList />}>
      <DriveFolderHierarchy />
    </Show>
  );
}

function DriveOverhaulHeader() {
  const { state, sidebar, actions, pinnedFolders } = useDriveView();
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
      <Show when={pinnedFolders}>
        {(pins) => (
          <DrivePinnedFoldersBar
            folders={sidebar.folders()}
            activeFolderId={state.projectId()}
            pinnedIds={pins().ids()}
            onTogglePin={(folderId) =>
              fireAndForget(pins().toggle(folderId), 'drive-pinned-folders')
            }
            onSelectFolder={state.selectFolder}
          />
        )}
      </Show>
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
              returnToList={() => navigation.clear()}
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
                    <Suspense fallback={<DriveContentSkeleton mode="list" />}>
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
              <Suspense fallback={<DriveDetailSkeleton />}>
                <SplitRouter.Outlet />
              </Suspense>
            </CollectionPanes>
          </ViewShell.Root>
        </SplitPanel.Body>
      </SplitPanel.Root>
    </DriveBreadcrumbs>
  );
}
