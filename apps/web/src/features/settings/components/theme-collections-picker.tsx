import { ROX_THEME_COLLECTIONS } from '@theme/themes';
import type { ThemeCollectionId, ThemeV3 } from '@theme/types/themeTypes';
import { themeCssVars } from '@theme/utils/themeCssVars';
import { createMemo, createSignal, For, Show } from 'solid-js';

type CollectionFilter = 'all' | Exclude<ThemeCollectionId, 'core'>;
type ModeFilter = 'all' | 'light' | 'dark';

/** Synchronizes `<meta name="theme-color">` on mobile browsers with the active theme rail color. */
export function syncThemeColorMeta(theme: ThemeV3): void {
  if (typeof document === 'undefined') return;
  const color =
    theme.colorTokens['rail-bg'] ??
    theme.colorTokens.page ??
    theme.colorTokens['surface-0'];
  if (!color) return;

  let meta = document.querySelector<HTMLMetaElement>(
    'meta[name="theme-color"]'
  );
  if (!meta) {
    meta = document.createElement('meta');
    meta.name = 'theme-color';
    document.head.appendChild(meta);
  }
  meta.content = color;
}

function CollectionThemePreview(props: { theme: ThemeV3 }) {
  return (
    <div
      data-theme-light={String(props.theme.mode === 'light')}
      class="relative h-16 w-full overflow-hidden rounded-lg border border-edge-muted"
      style={{
        ...themeCssVars(props.theme),
        '--color-panel': props.theme.colorTokens.panel,
        background: props.theme.colorTokens['rail-bg'],
      }}
    >
      <div class="flex h-full w-full">
        {/* Rail strip */}
        <div
          class="flex w-[22%] flex-col items-center gap-1.5 border-r p-1.5"
          style={{
            background: props.theme.colorTokens['rail-bg'],
            'border-color': props.theme.colorTokens['rail-edge'],
          }}
        >
          <span
            class="size-3 rounded-md"
            style={{
              background: props.theme.colorTokens['rail-active'],
            }}
          />
          <span
            class="size-2 rounded-sm opacity-65"
            style={{
              background: props.theme.colorTokens['rail-ink'],
            }}
          />
          <span
            class="mt-auto size-2 rounded-full"
            style={{
              background: props.theme.colorTokens['rail-badge'],
            }}
          />
        </div>
        {/* Panel surface */}
        <div
          class="flex flex-1 flex-col gap-1.5 p-2"
          style={{
            background: props.theme.colorTokens.panel,
          }}
        >
          <div class="flex items-center gap-1.5">
            <span
              class="h-1.5 w-1/2 rounded-sm"
              style={{
                background: props.theme.colorTokens['content-0'],
                opacity: 0.75,
              }}
            />
            <span
              class="ml-auto h-1.5 w-4 rounded-sm"
              style={{
                background: props.theme.colorTokens.accent,
              }}
            />
          </div>
          <span
            class="h-1 w-4/5 rounded-sm"
            style={{
              background: props.theme.colorTokens['content-2'],
              opacity: 0.45,
            }}
          />
          <div
            class="mt-auto flex items-center justify-between rounded border px-1.5 py-1"
            style={{
              background: props.theme.colorTokens['surface-0'],
              'border-color': props.theme.colorTokens.edge,
            }}
          >
            <span
              class="h-1 w-2/3 rounded-sm"
              style={{
                background: props.theme.colorTokens['content-2'],
                opacity: 0.35,
              }}
            />
            <span
              class="size-2 rounded-full"
              style={{
                background: props.theme.colorTokens.accent,
              }}
            />
          </div>
        </div>
      </div>
    </div>
  );
}

function ThemeCard(props: {
  theme: ThemeV3;
  selected: boolean;
  onSelect: (theme: ThemeV3) => void;
}) {
  return (
    <button
      type="button"
      aria-pressed={props.selected}
      onClick={() => props.onSelect(props.theme)}
      class="group flex min-w-0 flex-col gap-1.5 rounded-xl border p-2 text-left transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent"
      classList={{
        'border-accent bg-selected ring-2 ring-accent/25': props.selected,
        'border-edge-muted bg-panel hover:border-edge': !props.selected,
      }}
    >
      <CollectionThemePreview theme={props.theme} />
      <div class="flex min-w-0 items-center justify-between gap-2 px-0.5">
        <span class="truncate text-xs font-medium text-ink">
          {props.theme.name.replace(/ · (Светлая|Тёмная)$/, '')}
        </span>
        <span
          class="size-2 shrink-0 rounded-full"
          style={{
            background: props.theme.colorTokens.accent,
          }}
        />
      </div>
    </button>
  );
}

export function ThemeCollectionsPicker(props: {
  selectedThemeId: string;
  onSelectTheme: (theme: ThemeV3) => void;
  defaultCollection?: CollectionFilter;
  defaultMode?: ModeFilter;
}) {
  const [activeCollection, setActiveCollection] =
    createSignal<CollectionFilter>(props.defaultCollection ?? 'all');
  const [modeFilter, setModeFilter] = createSignal<ModeFilter>(
    props.defaultMode ?? 'all'
  );

  const tabs: { id: CollectionFilter; label: string }[] = [
    { id: 'all', label: 'Все' },
    ...ROX_THEME_COLLECTIONS.map((col) => ({ id: col.id, label: col.label })),
  ];

  const modes: { id: ModeFilter; label: string }[] = [
    { id: 'all', label: 'Светлые и тёмные' },
    { id: 'light', label: 'Светлые' },
    { id: 'dark', label: 'Тёмные' },
  ];

  const visibleCollections = createMemo(() => {
    const selected = activeCollection();
    const list =
      selected === 'all'
        ? ROX_THEME_COLLECTIONS
        : ROX_THEME_COLLECTIONS.filter((col) => col.id === selected);
    const mode = modeFilter();
    return list.map((col) => ({
      ...col,
      lightThemes:
        mode === 'dark' ? [] : col.themes.filter((t) => t.mode === 'light'),
      darkThemes:
        mode === 'light' ? [] : col.themes.filter((t) => t.mode === 'dark'),
    }));
  });

  const handleSelect = (theme: ThemeV3) => {
    syncThemeColorMeta(theme);
    props.onSelectTheme(theme);
  };

  return (
    <section
      class="flex flex-col gap-4"
      aria-label="Коллекции авторских тем Rox"
    >
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div
          role="tablist"
          aria-label="Фильтр коллекций тем"
          class="flex flex-wrap items-center gap-1"
        >
          <For each={tabs}>
            {(tab) => (
              <button
                type="button"
                role="tab"
                aria-selected={activeCollection() === tab.id}
                onClick={() => setActiveCollection(tab.id)}
                class="rounded-lg px-2.5 py-1.5 text-xs font-medium transition-colors"
                classList={{
                  'bg-accent text-white': activeCollection() === tab.id,
                  'bg-panel text-ink-muted hover:bg-hover hover:text-ink':
                    activeCollection() !== tab.id,
                }}
              >
                {tab.label}
              </button>
            )}
          </For>
        </div>

        <div
          role="group"
          class="flex items-center gap-1 rounded-lg border border-edge-muted bg-panel p-0.5"
          aria-label="Фильтр по яркости"
        >
          <For each={modes}>
            {(mode) => (
              <button
                type="button"
                aria-pressed={modeFilter() === mode.id}
                onClick={() => setModeFilter(mode.id)}
                class="rounded-md px-2 py-1 text-xs transition-colors"
                classList={{
                  'bg-surface-0 font-medium text-ink shadow-xs':
                    modeFilter() === mode.id,
                  'text-ink-muted hover:text-ink': modeFilter() !== mode.id,
                }}
              >
                {mode.label}
              </button>
            )}
          </For>
        </div>
      </div>

      <div class="flex flex-col gap-6">
        <For each={visibleCollections()}>
          {(collection) => (
            <div class="flex flex-col gap-3">
              <div class="flex flex-col gap-0.5">
                <h3 class="text-sm font-semibold text-ink">
                  {collection.label}
                </h3>
                <p class="text-xs text-ink-muted">{collection.description}</p>
              </div>

              <Show when={collection.lightThemes.length > 0}>
                <div class="flex flex-col gap-2">
                  <span class="text-[11px] font-medium uppercase tracking-wide text-ink-subtle">
                    Светлые ({collection.lightThemes.length})
                  </span>
                  <div class="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
                    <For each={collection.lightThemes}>
                      {(theme) => (
                        <ThemeCard
                          theme={theme}
                          selected={props.selectedThemeId === theme.id}
                          onSelect={handleSelect}
                        />
                      )}
                    </For>
                  </div>
                </div>
              </Show>

              <Show when={collection.darkThemes.length > 0}>
                <div class="flex flex-col gap-2">
                  <span class="text-[11px] font-medium uppercase tracking-wide text-ink-subtle">
                    Тёмные ({collection.darkThemes.length})
                  </span>
                  <div class="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
                    <For each={collection.darkThemes}>
                      {(theme) => (
                        <ThemeCard
                          theme={theme}
                          selected={props.selectedThemeId === theme.id}
                          onSelect={handleSelect}
                        />
                      )}
                    </For>
                  </div>
                </div>
              </Show>
            </div>
          )}
        </For>
      </div>
    </section>
  );
}
