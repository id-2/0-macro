import { usePreference } from '@app/lib/preferences/use-preference';
import { toast } from '@core/component/Toast/Toast';
import CaretDownIcon from '@icon/system/regular/caret-down.svg';
import PlusIcon from '@icon/system/regular/plus.svg';
import TrashIcon from '@icon/system/regular/trash.svg';
import XIcon from '@icon/system/regular/x.svg';
import { cn } from '@ui';
import { createEffect, createMemo, createSignal, For, Show } from 'solid-js';

export const CHANNEL_TABS_PREFERENCE_KEY = 'macro:channels:tabs:v1';
export const MAX_CHANNEL_TAB_TITLE_LENGTH = 64;

export type ChannelTabKind =
  | 'chat'
  | 'files'
  | 'tasks'
  | 'document'
  | 'database'
  | 'external_link';

export type ChannelTabItem = {
  id: string;
  kind: ChannelTabKind;
  title: string;
  targetEntityId?: string;
  targetUrl?: string;
  builtin?: boolean;
};

export type CreateChannelTabPayload = {
  channelId: string;
  kind: Exclude<ChannelTabKind, 'chat' | 'files' | 'tasks'>;
  title: string;
  targetEntityId?: string;
  targetUrl?: string;
};

/** The server refused a tab change because the viewer's role does not allow it. */
export class ChannelTabRefusedError extends Error {}

/** Optional remote API adapter so server-backed persistence can plug in cleanly. */
export type ChannelTabsApiAdapter = {
  listTabs?: (channelId: string) => Promise<ChannelTabItem[] | undefined>;
  createTab?: (payload: CreateChannelTabPayload) => Promise<ChannelTabItem>;
  deleteTab?: (channelId: string, tabId: string) => Promise<void>;
  reorderTabs?: (channelId: string, orderedIds: string[]) => Promise<void>;
};

export const BUILTIN_CHANNEL_TABS: readonly ChannelTabItem[] = [
  { id: 'chat', kind: 'chat', title: 'Чат', builtin: true },
  { id: 'files', kind: 'files', title: 'Файлы', builtin: true },
  { id: 'tasks', kind: 'tasks', title: 'Задачи', builtin: true },
];

export type AddMenuAction =
  | 'document'
  | 'database'
  | 'external_link'
  | 'manage';

export function isSafeExternalUrl(raw: string): boolean {
  const trimmed = raw.trim();
  if (!trimmed || /\s/.test(trimmed)) return false;
  try {
    const parsed = new URL(trimmed);
    return parsed.protocol === 'https:' || parsed.protocol === 'http:';
  } catch {
    return false;
  }
}

function createTabId(): string {
  if (
    typeof crypto !== 'undefined' &&
    typeof crypto.randomUUID === 'function'
  ) {
    return crypto.randomUUID();
  }
  return `tab-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

export type ChannelTabsBarProps = {
  channelId: string;
  activeTabId?: string;
  onSelectTab?: (tab: ChannelTabItem) => void;
  apiAdapter?: ChannelTabsApiAdapter;
  class?: string;
};

/**
 * Per-channel tab bar with built-in (`Чат`, `Файлы`, `Задачи`) and customizable
 * pinned tabs persisted locally via `usePreference` with an optional API adapter.
 */
export function ChannelTabsBar(props: ChannelTabsBarProps) {
  const [tabsByChannel, setTabsByChannel] = usePreference<
    Record<string, ChannelTabItem[]>
  >(CHANNEL_TABS_PREFERENCE_KEY, { default: {} });

  const [internalActiveId, setInternalActiveId] = createSignal('chat');
  const [menuOpen, setMenuOpen] = createSignal(false);
  const [creatingKind, setCreatingKind] = createSignal<
    Exclude<AddMenuAction, 'manage'> | undefined
  >();
  const [manageOpen, setManageOpen] = createSignal(false);
  const [draftTitle, setDraftTitle] = createSignal('');
  const [draftTarget, setDraftTarget] = createSignal('');
  const [formError, setFormError] = createSignal<string | undefined>();

  createEffect(() => {
    const channelId = props.channelId;
    const listTabs = props.apiAdapter?.listTabs;
    if (!listTabs) return;
    let cancelled = false;
    void listTabs(channelId)
      .then((remoteTabs) => {
        if (cancelled || !remoteTabs || remoteTabs.length === 0) return;
        const customRemote = remoteTabs.filter((tab) => !tab.builtin);
        if (customRemote.length === 0) return;
        setTabsByChannel((prev) => ({
          ...prev,
          [channelId]: customRemote,
        }));
      })
      .catch(() => {
        // Offline / local dev fallback: keep local preference cache.
      });
    return () => {
      cancelled = true;
    };
  });

  const customTabs = createMemo(() => tabsByChannel()[props.channelId] ?? []);

  const allTabs = createMemo<ChannelTabItem[]>(() => [
    ...BUILTIN_CHANNEL_TABS,
    ...customTabs(),
  ]);

  const activeId = () => props.activeTabId ?? internalActiveId();

  const selectTab = (tab: ChannelTabItem) => {
    if (props.activeTabId === undefined) {
      setInternalActiveId(tab.id);
    }
    props.onSelectTab?.(tab);
  };

  const resetForm = () => {
    setCreatingKind(undefined);
    setDraftTitle('');
    setDraftTarget('');
    setFormError(undefined);
  };

  const openMenuAction = (action: AddMenuAction) => {
    setMenuOpen(false);
    setFormError(undefined);
    if (action === 'manage') {
      resetForm();
      setManageOpen(true);
      return;
    }
    setManageOpen(false);
    setCreatingKind(action);
  };

  const submitCreate = async (event: Event) => {
    event.preventDefault();
    const kind = creatingKind();
    if (!kind) return;

    const title = draftTitle().trim();
    if (!title) {
      setFormError('Введите название вкладки');
      return;
    }
    if (title.length > MAX_CHANNEL_TAB_TITLE_LENGTH) {
      setFormError(
        `Название не должно превышать ${MAX_CHANNEL_TAB_TITLE_LENGTH} символов`
      );
      return;
    }

    const target = draftTarget().trim();
    if (kind === 'external_link') {
      if (!isSafeExternalUrl(target)) {
        setFormError('Укажите корректную ссылку http:// или https://');
        return;
      }
    } else if (!target) {
      setFormError('Укажите идентификатор объекта');
      return;
    }

    const payload: CreateChannelTabPayload = {
      channelId: props.channelId,
      kind,
      title,
      ...(kind === 'external_link'
        ? { targetUrl: target }
        : { targetEntityId: target }),
    };

    let nextTab: ChannelTabItem;
    if (props.apiAdapter?.createTab) {
      try {
        nextTab = await props.apiAdapter.createTab(payload);
      } catch (error) {
        if (error instanceof ChannelTabRefusedError) {
          setFormError('Недостаточно прав, чтобы добавить вкладку');
          return;
        }
        nextTab = {
          id: createTabId(),
          kind: payload.kind,
          title: payload.title,
          targetEntityId: payload.targetEntityId,
          targetUrl: payload.targetUrl,
        };
      }
    } else {
      nextTab = {
        id: createTabId(),
        kind: payload.kind,
        title: payload.title,
        targetEntityId: payload.targetEntityId,
        targetUrl: payload.targetUrl,
      };
    }

    setTabsByChannel((prev) => ({
      ...prev,
      [props.channelId]: [...(prev[props.channelId] ?? []), nextTab],
    }));

    resetForm();
    selectTab(nextTab);
  };

  /** Puts back the tabs a refused change replaced. */
  const restoreTabs = (channelId: string, tabs: ChannelTabItem[]) => {
    setTabsByChannel((prev) => ({ ...prev, [channelId]: tabs }));
    toast.failure('Недостаточно прав, чтобы изменить вкладки');
  };

  const removeCustomTab = async (tabId: string) => {
    const { channelId } = props;
    const previous = [...customTabs()];
    setTabsByChannel((prev) => ({
      ...prev,
      [props.channelId]: (prev[props.channelId] ?? []).filter(
        (tab) => tab.id !== tabId
      ),
    }));
    if (activeId() === tabId) {
      selectTab(BUILTIN_CHANNEL_TABS[0]);
    }
    try {
      await props.apiAdapter?.deleteTab?.(channelId, tabId);
    } catch (error) {
      if (error instanceof ChannelTabRefusedError)
        restoreTabs(channelId, previous);
      // Offline / local dev fallback: optimistic deletion remains local.
    }
  };

  const moveCustomTab = async (tabId: string, direction: -1 | 1) => {
    const { channelId } = props;
    const previous = [...customTabs()];
    const current = [...previous];
    const index = current.findIndex((tab) => tab.id === tabId);
    const nextIndex = index + direction;
    if (index < 0 || nextIndex < 0 || nextIndex >= current.length) return;
    const [item] = current.splice(index, 1);
    current.splice(nextIndex, 0, item);

    setTabsByChannel((prev) => ({
      ...prev,
      [props.channelId]: current,
    }));

    try {
      // Send only custom tab IDs (real UUIDs), never built-in keys like 'chat'.
      await props.apiAdapter?.reorderTabs?.(
        channelId,
        current.map((tab) => tab.id)
      );
    } catch (error) {
      if (error instanceof ChannelTabRefusedError)
        restoreTabs(channelId, previous);
      // Offline / local dev fallback: optimistic reorder remains local.
    }
  };

  return (
    <div
      class={cn(
        'relative flex shrink-0 flex-col border-b border-edge-muted bg-panel px-3',
        props.class
      )}
    >
      <div class="scrollbar-hidden flex items-center gap-1 overflow-x-auto overscroll-x-contain py-1.5">
        <div
          role="tablist"
          aria-label="Вкладки канала"
          class="flex min-w-0 items-center gap-1"
        >
          <For each={allTabs()}>
            {(tab) => (
              <button
                type="button"
                role="tab"
                aria-selected={activeId() === tab.id}
                class={cn(
                  'shrink-0 whitespace-nowrap rounded-md px-2.5 py-1 text-xs font-medium transition-colors outline-none focus-visible:ring-2 focus-visible:ring-accent',
                  activeId() === tab.id
                    ? 'bg-active text-ink'
                    : 'text-ink-muted hover:bg-surface-2 hover:text-ink'
                )}
                onClick={() => selectTab(tab)}
              >
                {tab.title}
              </button>
            )}
          </For>
        </div>

        <div class="relative shrink-0">
          <button
            type="button"
            aria-haspopup="menu"
            aria-expanded={menuOpen()}
            class="flex shrink-0 items-center gap-1 whitespace-nowrap rounded-md px-2 py-1 text-xs font-medium text-ink-muted hover:bg-surface-2 hover:text-ink outline-none focus-visible:ring-2 focus-visible:ring-accent"
            onClick={() => setMenuOpen((open) => !open)}
          >
            <PlusIcon class="size-3.5" />
            <span>Вкладка</span>
            <CaretDownIcon class="size-3" />
          </button>

          <Show when={menuOpen()}>
            <div
              role="menu"
              aria-label="Добавить вкладку"
              class="absolute top-full right-0 z-30 mt-1 flex w-52 flex-col rounded-lg border border-edge-muted bg-surface-1 p-1 shadow-lg"
            >
              <button
                type="button"
                role="menuitem"
                class="rounded-md px-2.5 py-1.5 text-left text-xs text-ink hover:bg-surface-2"
                onClick={() => openMenuAction('document')}
              >
                Закрепить документ
              </button>
              <button
                type="button"
                role="menuitem"
                class="rounded-md px-2.5 py-1.5 text-left text-xs text-ink hover:bg-surface-2"
                onClick={() => openMenuAction('database')}
              >
                Закрепить базу
              </button>
              <button
                type="button"
                role="menuitem"
                class="rounded-md px-2.5 py-1.5 text-left text-xs text-ink hover:bg-surface-2"
                onClick={() => openMenuAction('external_link')}
              >
                Внешняя ссылка
              </button>
              <div class="my-1 h-px bg-edge-muted" />
              <button
                type="button"
                role="menuitem"
                class="rounded-md px-2.5 py-1.5 text-left text-xs text-ink-muted hover:bg-surface-2 hover:text-ink"
                onClick={() => openMenuAction('manage')}
              >
                Управлять вкладками
              </button>
            </div>
          </Show>
        </div>
      </div>

      <Show when={creatingKind()}>
        {(kind) => (
          <form
            class="flex flex-wrap items-center gap-2 border-t border-edge-muted py-2"
            onSubmit={submitCreate}
          >
            <input
              type="text"
              aria-label="Название вкладки"
              placeholder="Название вкладки"
              maxLength={MAX_CHANNEL_TAB_TITLE_LENGTH}
              value={draftTitle()}
              onInput={(event) => setDraftTitle(event.currentTarget.value)}
              class="h-7 min-w-36 flex-1 rounded-md border border-edge-muted bg-surface-1 px-2 text-xs text-ink outline-none focus:border-accent"
            />
            <input
              type="text"
              aria-label={
                kind() === 'external_link' ? 'URL внешней ссылки' : 'ID объекта'
              }
              placeholder={
                kind() === 'external_link'
                  ? 'https://example.com'
                  : kind() === 'document'
                    ? 'ID документа'
                    : 'ID базы'
              }
              value={draftTarget()}
              onInput={(event) => setDraftTarget(event.currentTarget.value)}
              class="h-7 min-w-44 flex-1 rounded-md border border-edge-muted bg-surface-1 px-2 text-xs text-ink outline-none focus:border-accent"
            />
            <button
              type="submit"
              class="h-7 rounded-md bg-accent px-2.5 text-xs font-medium text-white"
            >
              Добавить
            </button>
            <button
              type="button"
              aria-label="Отменить"
              class="grid size-7 place-items-center rounded-md text-ink-muted hover:bg-surface-2 hover:text-ink"
              onClick={resetForm}
            >
              <XIcon class="size-3.5" />
            </button>
            <Show when={formError()}>
              {(message) => (
                <p role="alert" class="w-full text-[11px] text-red-500">
                  {message()}
                </p>
              )}
            </Show>
          </form>
        )}
      </Show>

      <Show when={manageOpen()}>
        <div
          aria-label="Управление вкладками"
          class="flex flex-col gap-1.5 border-t border-edge-muted py-2"
        >
          <div class="flex items-center justify-between">
            <span class="text-xs font-medium text-ink">
              Управление вкладками
            </span>
            <button
              type="button"
              aria-label="Закрыть управление вкладками"
              class="grid size-6 place-items-center rounded-md text-ink-muted hover:bg-surface-2 hover:text-ink"
              onClick={() => setManageOpen(false)}
            >
              <XIcon class="size-3.5" />
            </button>
          </div>
          <Show
            when={customTabs().length > 0}
            fallback={
              <p class="text-xs text-ink-muted">
                Пользовательских вкладок пока нет.
              </p>
            }
          >
            <For each={customTabs()}>
              {(tab, index) => (
                <div class="flex items-center justify-between gap-2 rounded-md bg-surface-1 px-2 py-1">
                  <span class="truncate text-xs text-ink">{tab.title}</span>
                  <div class="flex shrink-0 items-center gap-1">
                    <button
                      type="button"
                      aria-label={`Переместить ${tab.title} выше`}
                      disabled={index() === 0}
                      class="rounded px-1.5 py-0.5 text-[11px] text-ink-muted hover:bg-surface-2 disabled:opacity-40"
                      onClick={() => moveCustomTab(tab.id, -1)}
                    >
                      ↑
                    </button>
                    <button
                      type="button"
                      aria-label={`Переместить ${tab.title} ниже`}
                      disabled={index() === customTabs().length - 1}
                      class="rounded px-1.5 py-0.5 text-[11px] text-ink-muted hover:bg-surface-2 disabled:opacity-40"
                      onClick={() => moveCustomTab(tab.id, 1)}
                    >
                      ↓
                    </button>
                    <button
                      type="button"
                      aria-label={`Удалить ${tab.title}`}
                      class="grid size-6 place-items-center rounded text-ink-muted hover:bg-surface-2 hover:text-red-500"
                      onClick={() => removeCustomTab(tab.id)}
                    >
                      <TrashIcon class="size-3.5" />
                    </button>
                  </div>
                </div>
              )}
            </For>
          </Show>
        </div>
      </Show>
    </div>
  );
}
