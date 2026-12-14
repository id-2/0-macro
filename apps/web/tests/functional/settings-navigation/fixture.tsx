import { MailImportPanel } from '@app/features/mail-import/components/mail-import-panel';
import type { MailImportSource } from '@app/features/mail-import/context/contracts';
import type {
  MailImportFailure,
  MailImportJob,
} from '@app/features/mail-import/core/mail-import';
import { createMailImportFlow } from '@app/features/mail-import/primitives/import-flow';
import {
  toMailImportJob,
  toMailImportRequest,
} from '@app/features/mail-import/queries/mail-import-source';
import type {
  ImportJob,
  ListImportsResponse,
} from '@service-email/generated/schemas';
import { type Result, ResultAsync } from 'neverthrow';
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
import { fireAndForget } from '@core/util/fireAndForget';
import { createMemo, createSignal, onMount, Show } from 'solid-js';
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
  const [jobs, setJobs] = createSignal<MailImportJob[]>([]);
  const [loading, setLoading] = createSignal(true);
  const [failed, setFailed] = createSignal(false);
  const [opened, setOpened] = createSignal('');
  const loadReceipt = async (
    path: string,
    init: RequestInit
  ): Promise<ImportJob> => {
    const response = await fetch(path, init);
    if (!response.ok) throw new Error('HTTP boundary rejected request');
    return response.json();
  };
  const loadHistory = async (): Promise<ListImportsResponse> => {
    const response = await fetch('/email/imports');
    if (!response.ok) throw new Error('History unavailable');
    return response.json();
  };
  const receive = async (
    path: string,
    init: RequestInit
  ): Promise<Result<MailImportJob, MailImportFailure>> => {
    const response = await ResultAsync.fromPromise(
      loadReceipt(path, init),
      () => 'request-failed' as const
    );
    return response.map((wire) => {
      const job = toMailImportJob(wire);
      setJobs((current) => [
        job,
        ...current.filter((old) => old.id !== job.id),
      ]);
      return job;
    });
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
      receive(`/email/imports/${id}/items/${key}`, {
        method: 'PUT',
        body: file,
        headers: { 'Content-Type': 'application/octet-stream' },
        signal,
      }),
  };
  const flow = createMailImportFlow(source, () => true);
  const refresh = async () => {
    setLoading(true);
    const result = await ResultAsync.fromPromise(
      loadHistory(),
      () => 'request-failed' as const
    );
    setLoading(false);
    setFailed(result.isErr());
    if (result.isOk()) setJobs(result.value.jobs.map(toMailImportJob));
  };
  onMount(() => {
    fireAndForget(refresh(), 'mail-import-fixture');
  });
  return (
    <SettingsPage title="Email">
      <MailImportPanel
        display={flow.display()}
        inboxes={[{ id: 'archive-inbox', address: 'archive@example.test' }]}
        inboxStatus="ready"
        onRefreshInboxes={() => {}}
        jobs={jobs()}
        historyLoading={loading()}
        historyFailed={failed()}
        onSelectFiles={flow.select}
        onConfirm={() => flow.dispatch({ t: 'confirm' })}
        onPause={() => flow.dispatch({ t: 'control', action: 'pause' })}
        onCancel={() => flow.dispatch({ t: 'control', action: 'cancel' })}
        onReset={() => flow.dispatch({ t: 'reset' })}
        onRetryPlan={() => flow.dispatch({ t: 'retry-plan' })}
        onOpenJob={(id) => flow.dispatch({ t: 'open', id })}
        onRefreshHistory={() => {
          fireAndForget(refresh(), 'mail-import-fixture');
        }}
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

document.documentElement.dataset.touchDevice = String(isTouchDevice());
applyTheme(macroLightTheme.id);

const root = document.getElementById('root');
if (!root) throw new Error('Missing fixture root');
render(() => <SettingsNavigationFixture />, root);
