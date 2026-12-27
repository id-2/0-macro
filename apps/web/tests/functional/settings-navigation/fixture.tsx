import { MailImportPanel } from '@app/features/mail-import/components/mail-import-panel';
import type { MailImportSource } from '@app/features/mail-import/context/contracts';
import type {
  MailImportFailure,
  MailImportItemReceipt,
  MailImportJob,
  MailImportRollback,
} from '@app/features/mail-import/core/mail-import';
import { createMailImportFlow } from '@app/features/mail-import/primitives/import-flow';
import { mailImportKeys } from '@app/features/mail-import/queries/keys';
import { createMailImportHistory } from '@app/features/mail-import/queries/mail-import-history';
import {
  toMailImportItemReceipt,
  toMailImportJob,
  toMailImportRequest,
  toMailImportRollback,
  updateMailImportHistory,
  updateMailImportHistoryItem,
} from '@app/features/mail-import/queries/mail-import-source';
import type {
  ImportItemReceipt,
  ImportJob,
  ImportRollbackReport,
  ListImportsResponse,
} from '@service-email/generated/schemas';
import { QueryClient } from '@tanstack/solid-query';
import { err, ok, type Result, ResultAsync } from 'neverthrow';
import '../../../src/index.css';
import { useViewShell, ViewShell } from '@app/components/view-shell';
import { SettingsSearchTarget } from '@app/features/settings/components/settings-search-target';
import { SettingsSidebar } from '@app/features/settings/components/settings-sidebar';
import {
  type SettingsSearchResult,
  searchSettings,
} from '@app/features/settings/core/settings-search';
import {
  SettingsPage,
  SettingsSection,
} from '@app/features/settings/primitives';
import { macroLightTheme } from '@app/features/theme/themes/rox-light';
import { applyTheme } from '@app/features/theme/utils/themeUtils';
import type { SettingsTab } from '@core/constant/SettingsState';
import { SETTINGS_TAB_GROUPS } from '@core/constant/settingsTabsConfig';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { createMemo, createSignal, onCleanup, Show } from 'solid-js';
import { render } from 'solid-js/web';

const GROUPS = SETTINGS_TAB_GROUPS.map((group) => ({
  ...group,
  items: group.items.filter((item) => item.tab !== 'Harness'),
})).filter((group) => group.items.length > 0);

function SettingsNavigationBar() {
  const shell = useViewShell();
  return (
    <Show when={shell.aside.isCollapsed() || shell.aside.isOverlay()}>
      <ViewShell.TopBar touch />
    </Show>
  );
}

/** The actual panel/controller with an explicit HTTP test boundary, not an app auth replacement. */
function MailImportFixture() {
  const account = { userId: 'fixture-account', session: 1 };
  const queryClient = new QueryClient();
  queryClient.mount();
  onCleanup(() => {
    queryClient.unmount();
    queryClient.clear();
  });
  const [opened, setOpened] = createSignal('');
  // tooling/mail_archive/verify_browser_import.py puts a real service behind
  // this page and names one of its inboxes.
  const inboxId =
    new URLSearchParams(window.location.search).get('inbox') ?? 'archive-inbox';
  const historyKey = mailImportKeys.historyPages(
    account.userId,
    account.session
  ).queryKey;
  const loadReceipt = async <T,>(
    path: string,
    init: RequestInit
  ): Promise<T> => {
    const response = await fetch(path, init);
    if (!response.ok) throw new Error('HTTP boundary rejected request');
    return response.json();
  };
  const loadHistory = async (
    signal: AbortSignal,
    cursor?: string
  ): Promise<ListImportsResponse> => {
    const url = new URL('/email/imports', window.location.origin);
    if (cursor !== undefined) url.searchParams.set('cursor', cursor);
    const response = await fetch(url, { signal });
    if (!response.ok) throw new Error('History unavailable');
    return response.json();
  };
  const receive = async (
    path: string,
    init: RequestInit
  ): Promise<Result<MailImportJob, MailImportFailure>> => {
    const response = await ResultAsync.fromPromise(
      loadReceipt<ImportJob>(path, init),
      () => 'request-failed' as const
    );
    if (response.isErr()) return err(response.error);
    const job = toMailImportJob(response.value);
    await updateMailImportHistory(queryClient, historyKey, job, () => true);
    return ok(job);
  };
  const receiveItem = async (
    path: string,
    init: RequestInit
  ): Promise<Result<MailImportItemReceipt, MailImportFailure>> => {
    const response = await ResultAsync.fromPromise(
      loadReceipt<ImportItemReceipt>(path, init),
      () => 'request-failed' as const
    );
    if (response.isErr()) return err(response.error);
    const receipt = toMailImportItemReceipt(response.value);
    await updateMailImportHistoryItem(
      queryClient,
      historyKey,
      receipt,
      () => true
    );
    return ok(receipt);
  };
  const receiveRollback = async (
    id: string,
    init: RequestInit
  ): Promise<Result<MailImportRollback, MailImportFailure>> => {
    const response = await ResultAsync.fromPromise(
      loadReceipt<ImportRollbackReport>(`/email/imports/${id}/rollback`, init),
      () => 'request-failed' as const
    );
    return response.map(toMailImportRollback);
  };
  const source: MailImportSource = {
    create: (plan, signal) =>
      receive('/email/imports', {
        method: 'POST',
        body: JSON.stringify(toMailImportRequest(plan)),
        headers: { 'Content-Type': 'application/json' },
        signal,
      }),
    get: (id, signal) => receive(`/email/imports/${id}`, { signal }),
    control: (id, action, signal) =>
      receive(`/email/imports/${id}/control`, {
        method: 'POST',
        body: JSON.stringify({ action }),
        headers: { 'Content-Type': 'application/json' },
        signal,
      }),
    upload: (id, key, file, signal) =>
      receiveItem(`/email/imports/${id}/items/${key}?receipt=item`, {
        method: 'PUT',
        body: file,
        headers: { 'Content-Type': 'application/octet-stream' },
        signal,
      }),
    item: (id, key, signal) =>
      receiveItem(`/email/imports/${id}/items/${key}`, { signal }),
    previewRollback: (id, signal) => receiveRollback(id, { signal }),
    rollBack: (id, signal) => receiveRollback(id, { method: 'POST', signal }),
  };
  const flow = createMailImportFlow(source, () => true);
  const history = createMailImportHistory({
    account,
    client: {
      listMailImports: async (signal, cursor) =>
        ok(await loadHistory(signal, cursor)),
    },
    queryClient,
    assertAccount: () => {},
  });
  return (
    <SettingsPage title="Email">
      <MailImportPanel
        display={flow.display()}
        inboxes={[{ id: inboxId, address: 'archive@example.test' }]}
        inboxStatus="ready"
        onRefreshInboxes={() => {}}
        jobs={history.jobs()}
        historyLoading={history.loading()}
        historyFailed={history.failed()}
        historyFetching={history.fetching()}
        historyPaused={history.paused()}
        historyHasMore={history.hasMore()}
        historyLoadingMore={history.loadingMore()}
        historyLoadMoreFailed={history.loadMoreFailed()}
        onSelectFiles={flow.select}
        onConfirm={() => flow.dispatch({ t: 'confirm' })}
        onPause={() => flow.dispatch({ t: 'control', action: 'pause' })}
        onCancel={() => flow.dispatch({ t: 'control', action: 'cancel' })}
        onReset={() => flow.dispatch({ t: 'reset' })}
        onRetryPlan={() => flow.dispatch({ t: 'retry-plan' })}
        onOpenJob={(id) => flow.dispatch({ t: 'open', id })}
        onPreviewRollback={() => flow.dispatch({ t: 'preview-rollback' })}
        onDismissRollback={() => flow.dispatch({ t: 'dismiss-rollback' })}
        onConfirmRollback={() => flow.dispatch({ t: 'confirm-rollback' })}
        onRefreshHistory={history.refresh}
        onLoadMoreHistory={history.loadMore}
        onOpenThread={(id) => setOpened(`/app/mail/${encodeURIComponent(id)}`)}
      />
      <Show when={opened()}>
        <p data-testid="opened-import-thread">{opened()}</p>
      </Show>
    </SettingsPage>
  );
}

function SettingsNavigationFixture() {
  const [activeTab, setActiveTab] = createSignal<SettingsTab>('Account');
  const [searchQuery, setSearchQuery] = createSignal('');
  const [searchSelection, setSearchSelection] =
    createSignal<SettingsSearchResult>();
  const [underneathClicks, setUnderneathClicks] = createSignal(0);
  const results = createMemo(() => searchSettings(GROUPS, searchQuery()));

  const selectTab = (tab: SettingsTab) => {
    setSearchSelection(undefined);
    setActiveTab(tab);
  };

  return (
    <div
      class="flex h-screen w-screen flex-col bg-panel text-ink outline-none"
      tabIndex={0}
      data-settings-panel
    >
      <ViewShell.Root
        asidePreferenceKey="settings"
        resizable
        aside={{ preserveDuringResize: false }}
        main={{ preferredWidth: 960 }}
      >
        <ViewShell.Aside>
          <SettingsSidebar
            groups={GROUPS}
            results={results()}
            selectedResultId={
              searchSelection()?.tab === activeTab()
                ? searchSelection()?.id
                : undefined
            }
            onSelectResult={(result) => {
              selectTab(result.tab);
              setSearchSelection({ ...result });
            }}
            searchable
            searchQuery={searchQuery()}
            onSearchQueryChange={setSearchQuery}
            isItemActive={(tab) => activeTab() === tab}
            onSelect={selectTab}
          />
        </ViewShell.Aside>
        <ViewShell.Main class="relative">
          <SettingsNavigationBar />
          <div class="relative min-h-0 flex-1 overflow-hidden">
            <SettingsSearchTarget
              result={
                searchSelection()?.tab === activeTab()
                  ? searchSelection()
                  : undefined
              }
            >
              <Show when={activeTab() === 'CRM'}>
                <SettingsPage title="CRM">
                  <SettingsSection title="Overview">
                    <button
                      type="button"
                      class="h-[420px] w-full text-left"
                      onClick={() => setUnderneathClicks((count) => count + 1)}
                    >
                      Underneath clicks: {underneathClicks()}
                    </button>
                  </SettingsSection>
                  <SettingsSection title="Blocked domains">
                    <p>Excluded domains</p>
                  </SettingsSection>
                </SettingsPage>
              </Show>
              <Show when={activeTab() === 'Email'}>
                <MailImportFixture />
              </Show>
              <Show when={activeTab() !== 'CRM' && activeTab() !== 'Email'}>
                <SettingsPage title={activeTab()}>
                  <SettingsSection title="General">
                    <p>Settings section</p>
                  </SettingsSection>
                </SettingsPage>
              </Show>
            </SettingsSearchTarget>
          </div>
        </ViewShell.Main>
      </ViewShell.Root>
    </div>
  );
}

<<<<<<< HEAD
document.documentElement.dataset.touchDevice = String(isTouchDevice());
applyTheme(macroLightTheme.id);

||||||| 969dd62ca1
for (const [key, token] of Object.entries(themeCssVars(macroLightTheme))) {
  document.documentElement.style.setProperty(key, token);
}

=======
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
const root = document.getElementById('root');
if (!root) throw new Error('Missing fixture root');

if (new URLSearchParams(location.search).has('launcher')) {
  const { mountLauncherFixture } = await import('./launcher-fixture');
  mountLauncherFixture(root);
} else {
  for (const [key, token] of Object.entries(themeCssVars(macroLightTheme))) {
    document.documentElement.style.setProperty(key, token);
  }
  render(() => <SettingsNavigationFixture />, root);
}
