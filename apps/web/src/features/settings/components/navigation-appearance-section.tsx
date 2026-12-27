import {
  LEFT_DENS,
  TOP_DENS,
} from '@components/app/sidebar-next/density-config';
import { NavGlyph } from '@components/app/sidebar-next/nav-glyph';
import { SIDEBAR_NEXT_NAV_ITEMS } from '@components/app/sidebar-next/nav-items';
import {
  type SidebarDensity,
  type SidebarIconSet,
  type SidebarPosition,
  useSidebarPrefsOrFallback,
} from '@components/app/sidebar-next/use-sidebar-prefs';
import { cn } from '@ui';
import { createMemo, createSignal, For } from 'solid-js';

const DENSITY_OPTIONS: readonly SidebarDensity[] = ['A', 'B', 'C', 'D', 'E'];

const DENSITY_LABELS: Record<SidebarDensity, string> = {
  A: 'A · Просторный',
  B: 'B · Свободный',
  C: 'C · Стандарт',
  D: 'D · Компактный',
  E: 'E · Только иконки',
};

const POSITION_OPTIONS: readonly { value: SidebarPosition; label: string }[] = [
  { value: 'left', label: 'Слева' },
  { value: 'top', label: 'Сверху' },
];

const ICON_SET_OPTIONS: readonly { value: SidebarIconSet; label: string }[] = [
  { value: 'phosphor', label: 'Phosphor' },
  { value: 'rune', label: 'Rune Icons' },
];

/**
 * Settings section for Rox navigation overhaul: placement (Left/Top),
 * 5 density presets (A–E), icon library (Phosphor / Rune Icons),
 * visibility toggles, and drag-and-drop / arrow button reordering.
 */
export const NavigationAppearanceSection = () => {
  const {
    prefs,
    setSidebarPosition,
    setSidebarDensity,
    setSidebarIconSet,
    setSidebarItemVisible,
    reorderSidebarItems,
  } = useSidebarPrefsOrFallback();

  const [dragIndex, setDragIndex] = createSignal<number | null>(null);

  const orderedItems = createMemo(() => {
    const order = prefs().order;
    const byId = new Map<string, (typeof SIDEBAR_NEXT_NAV_ITEMS)[number]>(
      SIDEBAR_NEXT_NAV_ITEMS.map((item) => [item.id, item])
    );
    const result = [];
    const seen = new Set<string>();

    const home = byId.get('home');
    if (home) {
      result.push(home);
      seen.add('home');
    }

    for (const id of order) {
      if (seen.has(id)) continue;
      const item = byId.get(id);
      if (item) {
        result.push(item);
        seen.add(id);
      }
    }

    for (const item of SIDEBAR_NEXT_NAV_ITEMS) {
      if (!seen.has(item.id)) {
        result.push(item);
        seen.add(item.id);
      }
    }

    return result;
  });

  const orderIds = createMemo(() => orderedItems().map((item) => item.id));

  const densityDetail = (density: SidebarDensity) => {
    if (prefs().position === 'top') {
      const spec = TOP_DENS[density];
      return `${spec.height}px · ${spec.layout}`;
    }
    const spec = LEFT_DENS[density];
    return `${spec.width}px · ${spec.icon}px`;
  };

  const moveItem = (from: number, to: number) => {
    if (from === 0 || to === 0) return;
    reorderSidebarItems(from, to, orderIds());
  };

  return (
    <section
      aria-label="Навигация"
      data-settings-section="navigation-appearance"
      class="flex flex-col gap-6 rounded-xl border border-edge bg-panel p-5"
    >
      <div class="flex flex-col gap-1">
        <h3 class="text-sm font-semibold text-ink">Навигация</h3>
        <p class="text-xs text-ink-muted">
          Расположение панели, плотность, библиотека иконок и порядок разделов.
        </p>
      </div>

      {/* Placement: Left / Top */}
      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-ink-muted">Расположение</span>
        <div
          role="radiogroup"
          aria-label="Расположение навигации"
          class="inline-flex w-fit gap-1 rounded-lg bg-hover p-1"
        >
          <For each={POSITION_OPTIONS}>
            {(option) => {
              const selected = () => prefs().position === option.value;
              return (
                <button
                  type="button"
                  role="radio"
                  aria-checked={selected()}
                  data-nav-position-option={option.value}
                  class={cn(
                    'rounded-md px-3 py-1.5 text-xs font-medium transition-colors',
                    selected()
                      ? 'bg-[var(--color-rail-active)] text-[var(--color-rail-active-ink)] shadow-xs'
                      : 'text-ink-muted hover:text-ink'
                  )}
                  onClick={() => setSidebarPosition(option.value)}
                >
                  {option.label}
                </button>
              );
            }}
          </For>
        </div>
      </div>

      {/* Density: A–E */}
      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-ink-muted">Плотность (A–E)</span>
        <div
          role="radiogroup"
          aria-label="Плотность навигации"
          class="grid grid-cols-1 gap-1.5 sm:grid-cols-5"
        >
          <For each={DENSITY_OPTIONS}>
            {(option) => {
              const selected = () => prefs().density === option;
              return (
                <button
                  type="button"
                  role="radio"
                  aria-checked={selected()}
                  data-nav-density-option={option}
                  class={cn(
                    'flex flex-col items-start gap-0.5 rounded-lg border px-2.5 py-2 text-left transition-colors',
                    selected()
                      ? 'border-accent bg-[var(--color-rail-active)] text-[var(--color-rail-active-ink)]'
                      : 'border-edge bg-page text-ink-muted hover:bg-hover hover:text-ink'
                  )}
                  onClick={() => setSidebarDensity(option)}
                >
                  <span class="text-xs font-semibold leading-tight">
                    {DENSITY_LABELS[option]}
                  </span>
                  <span class="text-[10px] opacity-75">
                    {densityDetail(option)}
                  </span>
                </button>
              );
            }}
          </For>
        </div>
      </div>

      {/* Icon set: Phosphor / Rune Icons */}
      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-ink-muted">Иконки</span>
        <div
          role="radiogroup"
          aria-label="Набор иконок"
          class="inline-flex w-fit gap-1 rounded-lg bg-hover p-1"
        >
          <For each={ICON_SET_OPTIONS}>
            {(option) => {
              const selected = () => prefs().iconSet === option.value;
              return (
                <button
                  type="button"
                  role="radio"
                  aria-checked={selected()}
                  data-nav-icon-set-option={option.value}
                  class={cn(
                    'rounded-md px-3 py-1.5 text-xs font-medium transition-colors',
                    selected()
                      ? 'bg-[var(--color-rail-active)] text-[var(--color-rail-active-ink)] shadow-xs'
                      : 'text-ink-muted hover:text-ink'
                  )}
                  onClick={() => setSidebarIconSet(option.value)}
                >
                  {option.label}
                </button>
              );
            }}
          </For>
        </div>
      </div>

      {/* Reorder & visibility toggles */}
      <div class="flex flex-col gap-2">
        <span class="text-xs font-medium text-ink-muted">
          Порядок и видимость разделов
        </span>
        <ul class="flex flex-col divide-y divide-edge rounded-lg border border-edge bg-page">
          <For each={orderedItems()}>
            {(item, index) => {
              const isHome = () => item.id === 'home';
              const isVisible = () => isHome() || !prefs().hidden.has(item.id);
              return (
                <li
                  draggable={!isHome()}
                  data-nav-order-item={item.id}
                  class={cn(
                    'flex items-center justify-between gap-2 px-3 py-2 text-xs',
                    dragIndex() === index() && 'opacity-50'
                  )}
                  onDragStart={() => {
                    if (!isHome()) setDragIndex(index());
                  }}
                  onDragOver={(event) => {
                    if (!isHome()) event.preventDefault();
                  }}
                  onDrop={() => {
                    const from = dragIndex();
                    setDragIndex(null);
                    if (from !== null && from !== index() && !isHome()) {
                      moveItem(from, index());
                    }
                  }}
                  onDragEnd={() => setDragIndex(null)}
                >
                  <div class="flex min-w-0 items-center gap-2.5">
                    <NavGlyph
                      icon={item.icon}
                      iconActive={item.iconActive}
                      filled={isVisible()}
                      itemId={item.id}
                      iconSet={prefs().iconSet}
                      class="size-4 text-ink-muted"
                    />
                    <span class="truncate font-medium text-ink">
                      {item.label}
                    </span>
                    {isHome() && (
                      <span class="rounded bg-hover px-1.5 py-0.5 text-[10px] text-ink-muted">
                        закреплено
                      </span>
                    )}
                  </div>

                  <div class="flex shrink-0 items-center gap-1">
                    <button
                      type="button"
                      aria-label={`Выше: ${item.label}`}
                      disabled={isHome() || index() <= 1}
                      class="rounded px-1.5 py-1 text-ink-muted hover:bg-hover hover:text-ink disabled:opacity-30"
                      onClick={() => moveItem(index(), index() - 1)}
                    >
                      ↑
                    </button>
                    <button
                      type="button"
                      aria-label={`Ниже: ${item.label}`}
                      disabled={
                        isHome() || index() >= orderedItems().length - 1
                      }
                      class="rounded px-1.5 py-1 text-ink-muted hover:bg-hover hover:text-ink disabled:opacity-30"
                      onClick={() => moveItem(index(), index() + 1)}
                    >
                      ↓
                    </button>
                    <label class="ml-1 flex items-center gap-1.5">
                      <input
                        type="checkbox"
                        checked={isVisible()}
                        disabled={isHome()}
                        aria-label={`Показывать ${item.label}`}
                        onChange={(event) =>
                          setSidebarItemVisible(
                            item.id,
                            event.currentTarget.checked
                          )
                        }
                      />
                    </label>
                  </div>
                </li>
              );
            }}
          </For>
        </ul>
      </div>
    </section>
  );
};
