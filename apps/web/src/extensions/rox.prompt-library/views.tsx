// SolidJS views for `rox.prompt-library` using @rox-one/extension-sdk/ui.

import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  CountBadge,
  EmptyStatePanel,
  Input,
  Panel,
  Tabs,
  toast,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
import { createEffect, createMemo, createSignal, For, Show } from 'solid-js';
import {
  addPromptTemplate,
  DEFAULT_PROMPT_ENTRIES,
  extractVariables,
  filterPrompts,
  loadPromptLibrary,
  type PromptEntry,
  type PromptFilterTab,
  recordPromptUsage,
  removePromptEntry,
  savePromptLibrary,
  substituteVariables,
  togglePromptStar,
} from './model';

const listeners = new Set<() => void>();
let lastInsertedPrompt: string | undefined;

export function getLastInsertedPrompt(): string | undefined {
  return lastInsertedPrompt;
}

export function resetPromptLibraryRuntime(): void {
  listeners.clear();
  lastInsertedPrompt = undefined;
}

async function copyPromptText(text: string): Promise<boolean> {
  try {
    const clipboard = globalThis.navigator?.clipboard;
    if (clipboard && typeof clipboard.writeText === 'function') {
      await clipboard.writeText(text);
      return true;
    }
  } catch {
    return false;
  }
  return false;
}

export function PromptLibraryPanel(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const [entries, setEntries] = createSignal<PromptEntry[]>([
    ...DEFAULT_PROMPT_ENTRIES,
  ]);
  const [query, setQuery] = createSignal('');
  const [tab, setTab] = createSignal<PromptFilterTab>('all');
  const [selectedId, setSelectedId] = createSignal<string>(
    DEFAULT_PROMPT_ENTRIES[0]?.id ?? ''
  );
  const [varValues, setVarValues] = createSignal<Record<string, string>>({});
  const [newTitle, setNewTitle] = createSignal('');
  const [newCommand, setNewCommand] = createSignal('');
  const [newBody, setNewBody] = createSignal('');
  const [showAddForm, setShowAddForm] = createSignal(false);
  const [lastActionNote, setLastActionNote] = createSignal('');

  let mutationEpoch = 0;

  const hydrate = async () => {
    const epoch = mutationEpoch;
    const loaded = await loadPromptLibrary(props.host);
    if (props.host.context.signal.aborted || epoch !== mutationEpoch) return;
    setEntries(loaded);
    if (loaded.length > 0 && !loaded.some((e) => e.id === selectedId())) {
      setSelectedId(loaded[0].id);
    }
  };

  createEffect(() => {
    void hydrate();
  });

  const persist = async (next: PromptEntry[]) => {
    mutationEpoch += 1;
    setEntries(next);
    await savePromptLibrary(props.host, next);
    for (const listener of listeners) listener();
  };

  const visibleEntries = createMemo(() =>
    filterPrompts(entries(), query(), tab())
  );

  const selectedEntry = createMemo(() => {
    const current = entries().find((entry) => entry.id === selectedId());
    return current ?? visibleEntries()[0];
  });

  const activeVars = createMemo(() => {
    const entry = selectedEntry();
    return entry ? extractVariables(entry.body) : [];
  });

  const preview = createMemo(() => {
    const entry = selectedEntry();
    if (!entry) return { rendered: '', variables: [], unresolved: [] };
    return substituteVariables(entry.body, varValues());
  });

  const starredCount = createMemo(
    () => entries().filter((entry) => entry.starred).length
  );

  const handleToggleStar = (id: string) => {
    void persist(togglePromptStar(entries(), id));
  };

  const handleRemove = (id: string) => {
    const next = removePromptEntry(entries(), id);
    void persist(next);
    if (selectedId() === id) {
      setSelectedId(next[0]?.id ?? '');
    }
  };

  const handleAddTemplate = () => {
    const title = newTitle().trim();
    const body = newBody().trim();
    if (!title || !body) {
      setLastActionNote(t('error_template_required'));
      return;
    }
    const next = addPromptTemplate(
      entries(),
      { title, command: newCommand(), body, starred: true },
      Date.now()
    );
    void persist(next);
    setSelectedId(next[0]?.id ?? '');
    setNewTitle('');
    setNewCommand('');
    setNewBody('');
    setShowAddForm(false);
    setLastActionNote(t('status_template_saved'));
  };

  const handleInsert = async () => {
    const entry = selectedEntry();
    if (!entry) return;
    const text = preview().rendered;
    lastInsertedPrompt = text;
    await persist(recordPromptUsage(entries(), entry.id, Date.now()));
    const targetSession = props.target?.id;
    if (targetSession && props.host.permissions.has('sessions.write')) {
      try {
        await props.host.data.sessions.submit({
          sessionId: targetSession,
          turn: 0,
          cardId: 'prompt-library',
          value: { text },
        });
      } catch {
        // Keep clipboard / preview feedback even when host refuses session submit.
      }
    }
    setLastActionNote(t('status_inserted', { title: entry.title }));
    toast.success(t('status_inserted', { title: entry.title }));
  };

  const handleCopy = async () => {
    const entry = selectedEntry();
    if (!entry) return;
    const copied = await copyPromptText(preview().rendered);
    await persist(recordPromptUsage(entries(), entry.id, Date.now()));
    const key = copied ? 'status_copied' : 'status_copy_ready';
    setLastActionNote(t(key));
  };

  return (
    <Panel
      class="flex h-full flex-col gap-3 p-3"
      data-testid="prompt-library-panel"
    >
      <Panel.Header class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <h3 class="text-sm font-semibold text-ink">
            {t('panel_library_title')}
          </h3>
          <CountBadge count={entries().length} variant="neutral" />
          <Badge variant="outline" size="xs">
            {t('badge_starred_count', { count: starredCount() })}
          </Badge>
        </div>
        <Button
          size="xs"
          variant={showAddForm() ? 'outline' : 'primary'}
          onClick={() => setShowAddForm(!showAddForm())}
        >
          {showAddForm() ? t('action_cancel') : t('action_new_template')}
        </Button>
      </Panel.Header>

      <Panel.Body class="flex min-h-0 flex-1 flex-col gap-3 overflow-auto">
        <Show when={showAddForm()}>
          <Card variant="outlined" data-testid="prompt-library-add-form">
            <Card.Body class="flex flex-col gap-2 p-3">
              <Input
                size="sm"
                aria-label={t('aria_template_title')}
                placeholder={t('placeholder_template_title')}
                value={newTitle()}
                onInput={(
                  event: InputEvent & { currentTarget: HTMLInputElement }
                ) => setNewTitle(event.currentTarget.value)}
              />
              <Input
                size="sm"
                aria-label={t('aria_template_command')}
                placeholder={t('placeholder_template_command')}
                value={newCommand()}
                onInput={(
                  event: InputEvent & { currentTarget: HTMLInputElement }
                ) => setNewCommand(event.currentTarget.value)}
              />
              <Input
                size="sm"
                aria-label={t('aria_template_body')}
                placeholder={t('placeholder_template_body')}
                value={newBody()}
                onInput={(
                  event: InputEvent & { currentTarget: HTMLInputElement }
                ) => setNewBody(event.currentTarget.value)}
              />
              <div class="flex justify-end gap-2">
                <Button size="xs" variant="primary" onClick={handleAddTemplate}>
                  {t('action_save_template')}
                </Button>
              </div>
            </Card.Body>
          </Card>
        </Show>

        <div class="flex flex-wrap items-center gap-2">
          <Tabs
            aria-label={t('aria_filter_tabs')}
            size="xs"
            value={tab()}
            onChange={(value: PromptFilterTab) => setTab(value)}
            options={[
              { value: 'all', label: t('tab_all') },
              { value: 'starred', label: t('tab_starred') },
              { value: 'history', label: t('tab_history') },
            ]}
          />
          <div class="min-w-40 flex-1">
            <Input
              size="sm"
              type="search"
              aria-label={t('aria_search_prompts')}
              placeholder={t('placeholder_search')}
              value={query()}
              onInput={(
                event: InputEvent & { currentTarget: HTMLInputElement }
              ) => setQuery(event.currentTarget.value)}
            />
          </div>
        </div>

        <Show when={lastActionNote()}>
          <div
            class="text-xs text-ink-muted"
            role="status"
            data-testid="prompt-library-status"
          >
            {lastActionNote()}
          </div>
        </Show>

        <Show
          when={visibleEntries().length > 0}
          fallback={
            <EmptyStatePanel centered title={t('empty_title')}>
              <p class="text-xs text-ink-muted">{t('empty_body')}</p>
            </EmptyStatePanel>
          }
        >
          <div class="flex flex-col gap-2" data-testid="prompt-library-list">
            <For each={visibleEntries()}>
              {(entry) => (
                <Card
                  variant="outlined"
                  class={
                    selectedEntry()?.id === entry.id
                      ? 'border-edge bg-surface'
                      : 'border-edge-muted bg-panel'
                  }
                  data-testid={`prompt-item-${entry.id}`}
                >
                  <Card.Body class="flex flex-col gap-1.5 p-2.5">
                    <div class="flex flex-wrap items-center justify-between gap-2">
                      <div class="flex items-center gap-2">
                        <span class="text-xs font-semibold text-ink">
                          {entry.title}
                        </span>
                        <Badge variant="outline" size="xs">
                          /{entry.command}
                        </Badge>
                        <Show when={entry.starred}>
                          <Badge variant="success" size="xs">
                            {t('badge_starred')}
                          </Badge>
                        </Show>
                        <Show when={entry.kind === 'history'}>
                          <Badge variant="outline" size="xs">
                            {t('badge_history')}
                          </Badge>
                        </Show>
                      </div>
                      <div class="flex items-center gap-1">
                        <Button
                          size="xs"
                          variant="ghost"
                          onClick={() => setSelectedId(entry.id)}
                        >
                          {t('action_preview')}
                        </Button>
                        <Button
                          size="xs"
                          variant="ghost"
                          onClick={() => handleToggleStar(entry.id)}
                        >
                          {entry.starred
                            ? t('action_unstar')
                            : t('action_star')}
                        </Button>
                        <Button
                          size="xs"
                          variant="ghost"
                          onClick={() => handleRemove(entry.id)}
                        >
                          {t('action_delete')}
                        </Button>
                      </div>
                    </div>
                    <p class="text-xs text-ink-muted">{entry.body}</p>
                  </Card.Body>
                </Card>
              )}
            </For>
          </div>
        </Show>

        <Show when={selectedEntry()}>
          {(entry) => (
            <Card variant="outlined" data-testid="prompt-library-preview">
              <Card.Header class="pb-1">
                <Card.Title class="text-xs font-semibold text-ink">
                  {t('preview_heading', { title: entry().title })}
                </Card.Title>
              </Card.Header>
              <Card.Body class="flex flex-col gap-2 p-3">
                <Show when={activeVars().length > 0}>
                  <div class="flex flex-col gap-1.5">
                    <For each={activeVars()}>
                      {(varName) => (
                        <Input
                          size="sm"
                          aria-label={t('aria_var_input', { name: varName })}
                          placeholder={t('placeholder_var_value', {
                            name: varName,
                          })}
                          value={varValues()[varName] ?? ''}
                          onInput={(
                            event: InputEvent & {
                              currentTarget: HTMLInputElement;
                            }
                          ) =>
                            setVarValues({
                              ...varValues(),
                              [varName]: event.currentTarget.value,
                            })
                          }
                        />
                      )}
                    </For>
                  </div>
                </Show>

                <div
                  class="rounded border border-edge-muted bg-surface p-2 text-xs text-ink"
                  data-testid="prompt-rendered-preview"
                >
                  {preview().rendered}
                </div>

                <Show when={preview().unresolved.length > 0}>
                  <div class="text-xs text-ink-muted">
                    {t('preview_unresolved', {
                      vars: preview().unresolved.join(', '),
                    })}
                  </div>
                </Show>

                <div class="flex flex-wrap items-center gap-2">
                  <Button
                    size="xs"
                    variant="primary"
                    onClick={() => {
                      void handleInsert();
                    }}
                  >
                    {t('action_insert')}
                  </Button>
                  <Button
                    size="xs"
                    variant="outline"
                    onClick={() => {
                      void handleCopy();
                    }}
                  >
                    {t('action_copy')}
                  </Button>
                </div>
              </Card.Body>
            </Card>
          )}
        </Show>
      </Panel.Body>
    </Panel>
  );
}
