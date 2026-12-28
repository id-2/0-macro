import { t } from '@app/lib/i18n';
import { MobileDrawer } from '@components/app/mobile/MobileDrawer';
import { cn } from '@ui';
import { Show } from 'solid-js';
import { KbDialogs } from '../components/KbDialogs';
import { KbInspectorPane } from '../components/KbInspectorPane';
import { KbNavigationTree } from '../components/KbNavigationTree';
import { KbRecordList } from '../components/KbRecordList';
import {
  type KbDocumentActions,
  type KbInitialParams,
  KbProvider,
  useKb,
} from '../context/KbContext';

function KbShellInner() {
  const kb = useKb();
  const hasSelectedRecord = () => Boolean(kb.selectedRecordId());
  const drawerOpen = () => kb.mobileNavOpen() && kb.dialog().kind === 'closed';

  return (
    <div
      class="@container/kb relative flex h-full min-h-0 w-full flex-col overflow-hidden bg-surface touch:pt-(--mobile-content-inset-top)"
      data-testid="kb-view"
    >
      {/* The panes follow the room this view has, not the window: a split can
          be narrow on a wide screen. One pane, then list and preview, then
          navigation beside them. The preview takes its room only once a
          record is open, so nothing stands empty beside the list. */}
      <div
        class={cn(
          'grid h-full min-h-0 flex-1 grid-cols-1 grid-rows-[minmax(0,1fr)]',
          hasSelectedRecord()
            ? '@min-[44rem]/kb:grid-cols-[minmax(0,1fr)_minmax(0,1.15fr)] @min-[62rem]/kb:grid-cols-[clamp(13rem,20%,17rem)_minmax(0,1fr)_minmax(0,1.15fr)]'
            : '@min-[62rem]/kb:grid-cols-[clamp(13rem,20%,17rem)_minmax(0,1fr)]'
        )}
      >
        {/* Navigation tree; a drawer until the view is wide enough for it */}
        <aside class="hidden min-h-0 min-w-0 border-r border-edge-muted @min-[62rem]/kb:block">
          <KbNavigationTree />
        </aside>

        {/* Record list; the only pane of a narrow view until a record opens */}
        <section
          class={cn(
            'min-h-0 min-w-0',
            hasSelectedRecord() &&
              'hidden border-edge-muted @min-[44rem]/kb:block @min-[44rem]/kb:border-r'
          )}
        >
          <KbRecordList />
        </section>

        {/* Preview; replaces the list in a narrow view */}
        <Show when={hasSelectedRecord()}>
          <section class="min-h-0 min-w-0">
            <KbInspectorPane />
          </section>
        </Show>
      </div>

      {/* Navigation while the tree has no pane of its own */}
      <MobileDrawer open={drawerOpen()} onOpenChange={kb.setMobileNavOpen}>
        <MobileDrawer.Portal>
          <MobileDrawer.Overlay />
          <MobileDrawer.Content data-testid="kb-mobile-drawer">
            <MobileDrawer.Handle />
            <MobileDrawer.Title class="px-4 py-2 text-sm font-semibold text-ink">
              {t('kb.navigationTitle')}
            </MobileDrawer.Title>
            <MobileDrawer.ScrollBody>
              <KbNavigationTree />
            </MobileDrawer.ScrollBody>
          </MobileDrawer.Content>
        </MobileDrawer.Portal>
      </MobileDrawer>

      <KbDialogs />
    </div>
  );
}

export function KbView(props: {
  initial?: KbInitialParams;
  documentActions?: KbDocumentActions;
}) {
  return (
    <KbProvider
      initial={() => props.initial ?? {}}
      documentActions={props.documentActions}
    >
      <KbShellInner />
    </KbProvider>
  );
}
