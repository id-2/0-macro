import { t } from '@app/lib/i18n';
import { MobileDrawer } from '@components/app/mobile/MobileDrawer';
import { cn } from '@ui';
import { KbDialogs } from '../components/KbDialogs';
import { KbInspectorPane } from '../components/KbInspectorPane';
import { KbNavigationTree } from '../components/KbNavigationTree';
import { KbRecordList } from '../components/KbRecordList';
import { type KbInitialParams, KbProvider, useKb } from '../context/KbContext';

function KbShellInner() {
  const kb = useKb();
  const hasSelectedRecord = () => Boolean(kb.selectedRecordId());
  const drawerOpen = () => kb.mobileNavOpen() && kb.dialog().kind === 'closed';

  return (
    <div
      class="relative flex h-full min-h-0 w-full flex-col overflow-hidden bg-surface"
      data-testid="kb-view"
    >
      {/* Desktop 3-pane condensed split & Mobile single-pane list/detail switch */}
      <div class="grid h-full min-h-0 flex-1 grid-cols-1 lg:grid-cols-[240px_minmax(320px,1.05fr)_minmax(360px,1fr)]">
        {/* Left Navigation Tree (Desktop static pane) */}
        <aside class="hidden min-h-0 border-r border-edge-subtle lg:block">
          <KbNavigationTree />
        </aside>

        {/* Center List Pane (hidden on mobile when inspecting a record) */}
        <section
          class={cn(
            'min-h-0 border-r border-edge-subtle',
            hasSelectedRecord() ? 'hidden lg:block' : 'block'
          )}
        >
          <KbRecordList />
        </section>

        {/* Right Preview & Inspector Pane (shown full-width on mobile when selected) */}
        <section
          class={cn(
            'min-h-0',
            hasSelectedRecord() ? 'block' : 'hidden lg:block'
          )}
        >
          <KbInspectorPane />
        </section>
      </div>

      {/* Approved Option 1: Mobile Navigation Drawer (320-430px) */}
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

export function KbView(props: { initial?: KbInitialParams }) {
  return (
    <KbProvider initial={() => props.initial ?? {}}>
      <KbShellInner />
    </KbProvider>
  );
}
