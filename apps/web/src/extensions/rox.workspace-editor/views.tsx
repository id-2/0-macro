import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  CodeMirror,
  Dialog,
  EmptyStatePanel,
  FileTree,
  Input,
  Panel,
  SplitPanel,
  Surface,
  Tabs,
  ToggleSwitch,
  toast,
  useHostData,
  useHostSetting,
  useHostStorage,
  useHostTranslate,
  useTargetObject,
} from '@rox-one/extension-sdk/ui';
import { createEffect, createMemo, createSignal, For, Show } from 'solid-js';
import {
  applyReload,
  applyWritten,
  closeTab,
  type EditorTab,
  type FileEntryInfo,
  type FileSearchMatch,
  fileExtension,
  filterWorkspacePaths,
  isDirtyTab,
  loadEditorSession,
  loadWorkspaceFile,
  openTab,
  type RevisionConflict,
  type StoredWorkspaceFile,
  saveEditorSession,
  saveWorkspaceFileWithRevision,
  searchWorkspaceFiles,
  shouldShowPath,
  updateDraft,
  workspaceTreeKey,
} from './model';

export interface ConflictDialogProps {
  readonly host: ComponentProps['host'];
  readonly conflict: RevisionConflict;
  readonly onReload: () => void;
  readonly onOverwrite: () => void;
  readonly onClose?: () => void;
}

export function ConflictDialog(props: ConflictDialogProps) {
  const t = useHostTranslate(props.host);
  return (
    <Dialog
      open
      onOpenChange={(open: boolean) => {
        if (!open) props.onClose?.();
      }}
      aria-label={t('conflict_title')}
    >
      <Panel>
        <Panel.Header class="flex-col items-start gap-1 py-3">
          <Dialog.Title class="text-sm font-semibold text-ink">
            {t('conflict_title')}
          </Dialog.Title>
          <Dialog.Description class="text-xs text-ink-muted">
            {t('conflict_body')}
          </Dialog.Description>
        </Panel.Header>
        <Panel.Body class="p-4">
          <p class="font-mono text-xs text-ink-muted">{props.conflict.path}</p>
        </Panel.Body>
        <Dialog.Footer class="justify-end gap-2">
          <Show when={props.onClose}>
            {(onClose) => (
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={() => onClose()()}
              >
                {t('action_cancel')}
              </Button>
            )}
          </Show>
          <Button
            type="button"
            variant="secondary"
            size="sm"
            onClick={() => props.onReload()}
          >
            {t('conflict_reload')}
          </Button>
          <Button
            type="button"
            variant="danger"
            size="sm"
            onClick={() => props.onOverwrite()}
          >
            {t('conflict_overwrite')}
          </Button>
        </Dialog.Footer>
      </Panel>
    </Dialog>
  );
}

export function WorkspaceFilesPanel(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const target = useTargetObject(() => props.target);
  const excludedDirs = useHostSetting<string[]>(
    props.host,
    'excluded-directories',
    ['.git', 'node_modules', 'vendor']
  );
  const showHidden = useHostSetting<boolean>(props.host, 'show-hidden', true);

  const sessionState = useHostData(
    props.host,
    async (host) => {
      const id = target.id();
      if (!id || target.type() !== 'agent-session') return undefined;
      if (!host.permissions.has('sessions.read')) return undefined;
      try {
        return await host.data.sessions.get(id);
      } catch {
        return undefined;
      }
    },
    () => target.id()
  );

  const sessionId = () =>
    sessionState.data()?.ref.id ?? target.id() ?? 'default';

  const treeStorage = useHostStorage<FileEntryInfo[]>(
    props.host,
    () => workspaceTreeKey(sessionId()),
    []
  );

  const [tabs, setTabs] = createSignal<EditorTab[]>([]);
  const [activePath, setActivePath] = createSignal<string | null>(null);
  const [conflict, setConflict] = createSignal<RevisionConflict | null>(null);
  const [searchOpen, setSearchOpen] = createSignal(false);
  const [searchQuery, setSearchQuery] = createSignal('');
  const [isRegex, setIsRegex] = createSignal(false);
  const [searchHits, setSearchHits] = createSignal<readonly FileSearchMatch[]>(
    []
  );
  const [searchTruncated, setSearchTruncated] = createSignal(false);
  const [searchError, setSearchError] = createSignal<string | null>(null);
  const [goToOpen, setGoToOpen] = createSignal(false);
  const [goToQuery, setGoToQuery] = createSignal('');
  const [hydratedSession, setHydratedSession] = createSignal<string | null>(
    null
  );

  const canRead = () => props.host.permissions.has('files.read');
  const canWrite = () => props.host.permissions.has('files.write');

  const visibleEntries = createMemo(() =>
    (treeStorage.value() ?? []).filter(
      (entry) =>
        entry.kind !== 'directory' &&
        shouldShowPath(entry.name, excludedDirs.value(), showHidden.value())
    )
  );

  const filteredGoToEntries = createMemo(() =>
    filterWorkspacePaths(visibleEntries(), goToQuery())
  );

  const activeTab = createMemo(
    () => tabs().find((tab) => tab.path === activePath()) ?? null
  );

  const tabOptions = createMemo(() =>
    tabs().map((tab) => ({
      value: tab.path,
      label: tab.path.split('/').pop() ?? tab.path,
      tooltip: tab.path,
      dot: isDirtyTab(tab) ? true : undefined,
    }))
  );

  const openPath = async (path: string) => {
    if (!canRead()) return;
    const loaded = await loadWorkspaceFile(props.host, sessionId(), path);
    const nextTab: EditorTab = loaded
      ? {
          path: loaded.file.path,
          sha256: loaded.file.sha256,
          savedContent: loaded.file.content,
          draftContent: loaded.file.content,
          readOnly: loaded.file.readOnly || !canWrite(),
          scrollTop: 0,
          storageRevision: loaded.storageRevision,
        }
      : {
          path,
          sha256: '',
          savedContent: '',
          draftContent: '',
          readOnly: !canWrite(),
          scrollTop: 0,
        };
    const nextTabs = openTab(tabs(), nextTab);
    setTabs(nextTabs);
    setActivePath(path);
    await saveEditorSession(props.host, sessionId(), nextTabs, path);
  };

  createEffect(() => {
    const id = sessionId();
    if (!canRead() || hydratedSession() === id) return;
    setHydratedSession(id);
    void (async () => {
      const saved = await loadEditorSession(props.host, id);
      if (!saved || saved.tabs.length === 0) return;
      const restored: EditorTab[] = [];
      for (const meta of saved.tabs) {
        const loaded = await loadWorkspaceFile(props.host, id, meta.path);
        if (!loaded) continue;
        restored.push({
          path: loaded.file.path,
          sha256: loaded.file.sha256,
          savedContent: loaded.file.content,
          draftContent: loaded.file.content,
          readOnly: loaded.file.readOnly || !canWrite(),
          scrollTop: meta.scrollTop,
          storageRevision: loaded.storageRevision,
        });
      }
      if (restored.length > 0) {
        setTabs(restored);
        const nextActive =
          saved.activePath &&
          restored.some((tab) => tab.path === saved.activePath)
            ? saved.activePath
            : (restored[0]?.path ?? null);
        setActivePath(nextActive);
      }
    })();
  });

  const handleCloseTab = async (path: string) => {
    const next = closeTab(tabs(), activePath(), path);
    setTabs(next.tabs);
    setActivePath(next.activePath);
    await saveEditorSession(
      props.host,
      sessionId(),
      next.tabs,
      next.activePath
    );
  };

  const saveContent = async (
    content: string,
    forceOverwrite: boolean
  ): Promise<void> => {
    const tab = activeTab();
    if (!tab || tab.readOnly || !canWrite()) return;
    try {
      const res = await saveWorkspaceFileWithRevision(
        props.host,
        sessionId(),
        tab,
        content,
        forceOverwrite
      );
      if (res.status === 'conflict') {
        setConflict({
          path: tab.path,
          expectedSha256: tab.sha256,
          currentSha256: res.currentSha256,
          currentContent: res.currentContent,
        });
        return;
      }
      setConflict(null);
      setTabs((prev) =>
        applyWritten(prev, tab.path, res.sha256, content, res.storageRevision)
      );
      toast.success(t('toast_file_saved', { path: tab.path }));
    } catch {
      toast.failure(t('error_save_failed'));
    }
  };

  const handleReload = () => {
    const current = conflict();
    if (!current) return;
    setTabs((prev) => applyReload(prev, current));
    setConflict(null);
    toast.success(t('toast_file_reloaded', { path: current.path }));
  };

  const runSearch = async () => {
    const query = searchQuery();
    if (query.length === 0) {
      setSearchHits([]);
      setSearchTruncated(false);
      setSearchError(null);
      return;
    }
    const files: StoredWorkspaceFile[] = [];
    for (const entry of visibleEntries()) {
      const loaded = await loadWorkspaceFile(
        props.host,
        sessionId(),
        entry.name
      );
      if (loaded) files.push(loaded.file);
    }
    const outcome = searchWorkspaceFiles(files, query, isRegex());
    if (outcome.errorKey) {
      setSearchError(t(outcome.errorKey));
      setSearchHits([]);
      setSearchTruncated(false);
      return;
    }
    setSearchError(null);
    setSearchHits(outcome.hits);
    setSearchTruncated(outcome.truncated);
  };

  return (
    <SplitPanel.Root aria-label={t('panel_workspace_files')}>
      <SplitPanel.Header class="justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <h3 class="truncate text-sm font-medium text-ink">
            {t('panel_workspace_files')}
          </h3>
          <Show when={activeTab()}>
            {(tab) => (
              <Show when={tab().readOnly || !canWrite()}>
                <Badge variant="outline" size="xs">
                  {t('badge_read_only')}
                </Badge>
              </Show>
            )}
          </Show>
          <Show when={activeTab() && isDirtyTab(activeTab()!)}>
            <Badge variant="accent" size="xs">
              {t('badge_dirty')}
            </Badge>
          </Show>
        </div>
        <div class="flex shrink-0 items-center gap-1">
          <Button
            type="button"
            variant="ghost"
            size="sm"
            disabled={!canRead()}
            onClick={() => setGoToOpen(true)}
          >
            {t('action_go_to_file')}
          </Button>
          <Button
            type="button"
            variant="ghost"
            size="sm"
            disabled={!canRead()}
            onClick={() => setSearchOpen((prev) => !prev)}
          >
            {t('action_search')}
          </Button>
          <Button
            type="button"
            variant="primary"
            size="sm"
            disabled={!activeTab() || activeTab()!.readOnly || !canWrite()}
            onClick={() => {
              const tab = activeTab();
              if (tab) void saveContent(tab.draftContent, false);
            }}
          >
            {t('action_save')}
          </Button>
        </div>
      </SplitPanel.Header>

      <Show when={searchOpen() && canRead()}>
        <SplitPanel.Toolbar class="flex-col items-stretch gap-2">
          <div class="flex items-center gap-2">
            <Input
              value={searchQuery()}
              placeholder={t('placeholder_search_query')}
              aria-label={t('label_search_query')}
              size="sm"
              onInput={(e: Event & { currentTarget: HTMLInputElement }) =>
                setSearchQuery(e.currentTarget.value)
              }
            />
            <ToggleSwitch
              size="sm"
              checked={isRegex()}
              label={t('label_regex_mode')}
              onChange={(checked: boolean) => setIsRegex(checked)}
            />
            <Button
              type="button"
              variant="secondary"
              size="sm"
              onClick={() => {
                void runSearch();
              }}
            >
              {t('action_search')}
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              onClick={() => setSearchOpen(false)}
            >
              {t('action_close_search')}
            </Button>
          </div>
          <Show when={searchError()}>
            {(err) => <p class="text-xs text-failure">{err()}</p>}
          </Show>
          <Show when={searchQuery().length > 0 && !searchError()}>
            <div class="flex items-center gap-2">
              <Badge variant="outline" size="xs">
                {t('badge_hits_count', { count: searchHits().length })}
              </Badge>
              <Show when={searchTruncated()}>
                <span class="text-xs text-ink-muted">
                  {t('error_search_truncated')}
                </span>
              </Show>
            </div>
            <Show
              when={searchHits().length > 0}
              fallback={
                <p class="text-xs text-ink-muted">
                  {t('state_no_search_hits')}
                </p>
              }
            >
              <div
                aria-label={t('label_search_results')}
                class="flex max-h-36 flex-col gap-1 overflow-y-auto"
              >
                <For each={searchHits()}>
                  {(hit) => (
                    <Button
                      type="button"
                      variant="row"
                      size="sm"
                      fullWidth
                      class="justify-between text-left"
                      onClick={() => {
                        void openPath(hit.path);
                      }}
                    >
                      <span class="truncate font-mono text-xs text-ink">
                        {hit.path}
                      </span>
                      <span class="shrink-0 text-xs text-ink-muted">
                        {t('label_search_hit_location', {
                          line: hit.line,
                          column: hit.column,
                        })}
                      </span>
                    </Button>
                  )}
                </For>
              </div>
            </Show>
          </Show>
        </SplitPanel.Toolbar>
      </Show>

      <SplitPanel.Body class="flex min-h-0 flex-1 flex-col">
        <Show
          when={canRead()}
          fallback={
            <EmptyStatePanel
              centered
              title={t('state_permission_required')}
              description={t('perm_files_read_reason')}
            />
          }
        >
          <Show when={conflict()}>
            {(current) => (
              <ConflictDialog
                host={props.host}
                conflict={current()}
                onReload={handleReload}
                onOverwrite={() => {
                  const tab = activeTab();
                  if (tab) void saveContent(tab.draftContent, true);
                }}
                onClose={() => setConflict(null)}
              />
            )}
          </Show>

          <div class="grid min-h-0 flex-1 grid-cols-[minmax(10rem,16rem)_minmax(0,1fr)]">
            <Surface
              depth={1}
              class="flex min-h-0 flex-col overflow-y-auto border-r border-edge-divider p-2"
            >
              <Show
                when={visibleEntries().length > 0}
                fallback={
                  <EmptyStatePanel
                    centered
                    title={t('state_no_workspace_files')}
                    description={t('state_no_workspace_files_description')}
                    secondaryAction={{
                      label: t('action_refresh'),
                      onClick: () => {
                        void treeStorage.reload();
                      },
                    }}
                  />
                }
              >
                <FileTree.Root
                  items={visibleEntries()}
                  path={(item: FileEntryInfo) => item.name}
                  selected={activePath() ?? undefined}
                  aria-label={t('label_file_tree')}
                  onSelect={(item: FileEntryInfo) => {
                    void openPath(item.name);
                  }}
                >
                  {() => (
                    <>
                      <FileTree.Icon>
                        <span class="size-1.5 rounded-full bg-ink-muted" />
                      </FileTree.Icon>
                      <FileTree.Name />
                    </>
                  )}
                </FileTree.Root>
              </Show>
            </Surface>

            <div class="flex min-h-0 min-w-0 flex-col">
              <Show when={tabs().length > 0}>
                <div class="flex items-center justify-between gap-2 border-b border-edge-divider px-2 py-1.5">
                  <Tabs
                    aria-label={t('label_open_tabs')}
                    options={tabOptions()}
                    value={activePath() ?? undefined}
                    onChange={(nextPath: string) => setActivePath(nextPath)}
                    size="sm"
                    wrap
                  />
                  <Show when={activePath()}>
                    {(path) => (
                      <Button
                        type="button"
                        variant="ghost"
                        size="xs"
                        onClick={() => {
                          void handleCloseTab(path());
                        }}
                      >
                        {t('action_close_tab')}
                      </Button>
                    )}
                  </Show>
                </div>
              </Show>

              <div class="min-h-0 flex-1 overflow-hidden">
                <Show
                  when={activeTab()}
                  fallback={
                    <EmptyStatePanel
                      centered
                      title={t('state_no_open_file')}
                      description={t('help_revision')}
                    />
                  }
                >
                  {(tab) => (
                    <CodeMirror
                      text={tab().draftContent}
                      fileType={fileExtension(tab().path)}
                      readOnly={tab().readOnly || !canWrite()}
                      onTextChange={(nextText: string) => {
                        setTabs((prev) =>
                          updateDraft(prev, tab().path, nextText)
                        );
                      }}
                      onSave={async (nextText: string) => {
                        await saveContent(nextText, false);
                      }}
                    />
                  )}
                </Show>
              </div>
            </div>
          </div>
        </Show>
      </SplitPanel.Body>

      <SplitPanel.Footer class="justify-between gap-2 text-xs text-ink-muted">
        <span class="truncate font-mono">
          {activeTab()?.path ?? t('help_revision')}
        </span>
        <Show when={activeTab()?.sha256}>
          {(sha) => (
            <Badge variant="outline" size="xs">
              {sha().slice(0, 12)}
            </Badge>
          )}
        </Show>
      </SplitPanel.Footer>

      <Dialog
        open={goToOpen()}
        onOpenChange={setGoToOpen}
        aria-label={t('action_go_to_file')}
      >
        <Panel>
          <Panel.Header>
            <Dialog.Title class="text-sm font-semibold text-ink">
              {t('action_go_to_file')}
            </Dialog.Title>
          </Panel.Header>
          <Panel.Body class="flex flex-col gap-3 p-4">
            <Input
              value={goToQuery()}
              placeholder={t('placeholder_go_to_file')}
              aria-label={t('label_go_to_file_query')}
              onInput={(e: Event & { currentTarget: HTMLInputElement }) =>
                setGoToQuery(e.currentTarget.value)
              }
            />
            <Show
              when={filteredGoToEntries().length > 0}
              fallback={
                <p class="text-xs text-ink-muted">
                  {t('state_no_matching_files')}
                </p>
              }
            >
              <div class="flex max-h-60 flex-col gap-1 overflow-y-auto">
                <For each={filteredGoToEntries()}>
                  {(entry) => (
                    <Button
                      type="button"
                      variant="row"
                      size="sm"
                      fullWidth
                      class="justify-between text-left"
                      onClick={() => {
                        setGoToOpen(false);
                        setGoToQuery('');
                        void openPath(entry.name);
                      }}
                    >
                      <span class="truncate font-mono text-xs text-ink">
                        {entry.name}
                      </span>
                      <Badge variant="ghost" size="xs">
                        {t('action_open')}
                      </Badge>
                    </Button>
                  )}
                </For>
              </div>
            </Show>
          </Panel.Body>
          <Dialog.Footer class="justify-end">
            <Button
              type="button"
              variant="ghost"
              size="sm"
              onClick={() => setGoToOpen(false)}
            >
              {t('action_cancel')}
            </Button>
          </Dialog.Footer>
        </Panel>
      </Dialog>
    </SplitPanel.Root>
  );
}

export function WorkspaceBrowserPanel(props: ComponentProps) {
  return <WorkspaceFilesPanel host={props.host} target={props.target} />;
}

export function WorkspaceEditorSettingsPage(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const excluded = useHostSetting<string[]>(
    props.host,
    'excluded-directories',
    ['.git', 'node_modules', 'vendor']
  );
  const showHidden = useHostSetting<boolean>(props.host, 'show-hidden', true);

  const [excludedDraft, setExcludedDraft] = createSignal(
    excluded.value().join(', ')
  );
  const [saving, setSaving] = createSignal(false);

  const saveExcluded = async () => {
    setSaving(true);
    try {
      const parsed = excludedDraft()
        .split(',')
        .map((part) => part.trim())
        .filter((part) => part.length > 0);
      await excluded.set(parsed);
      toast.success(t('toast_settings_saved'));
    } catch {
      toast.failure(t('error_save_failed'));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Panel aria-label={t('panel_settings')}>
      <Panel.Header>
        <h3 class="text-sm font-medium text-ink">{t('panel_settings')}</h3>
      </Panel.Header>
      <Panel.Body scroll class="p-3">
        <Card variant="outlined">
          <Card.Body class="flex flex-col gap-3">
            <label class="flex flex-col gap-1 text-xs text-ink-muted">
              <span>{t('setting_excluded-directories_label')}</span>
              <Input
                value={excludedDraft()}
                aria-label={t('setting_excluded-directories_label')}
                onInput={(e: Event & { currentTarget: HTMLInputElement }) =>
                  setExcludedDraft(e.currentTarget.value)
                }
              />
            </label>
            <ToggleSwitch
              size="md"
              checked={showHidden.value()}
              label={t('setting_show-hidden_label')}
              onChange={(checked: boolean) => {
                void showHidden.set(checked);
              }}
            />
          </Card.Body>
          <Card.Footer class="justify-end">
            <Button
              type="button"
              variant="primary"
              size="sm"
              loading={saving()}
              onClick={() => {
                void saveExcluded();
              }}
            >
              {t('action_save_settings')}
            </Button>
          </Card.Footer>
        </Card>
      </Panel.Body>
    </Panel>
  );
}
