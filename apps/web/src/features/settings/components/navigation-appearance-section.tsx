import { t } from '@app/lib/i18n';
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
import ArrowDownIcon from '@icon/system/regular/arrow-down.svg';
import ArrowUpIcon from '@icon/system/regular/arrow-up.svg';
import { Button, cn, Tabs, ToggleSwitch } from '@ui';
import { createMemo, createSignal, createUniqueId, For, Show } from 'solid-js';
import { match } from 'ts-pattern';

const DENSITY_OPTIONS: readonly SidebarDensity[] = ['A', 'B', 'C', 'D', 'E'];

const densityLabel = (density: SidebarDensity): string =>
  match(density)
    .with('A', () => t('settingsNavigation.densityA'))
    .with('B', () => t('settingsNavigation.densityB'))
    .with('C', () => t('settingsNavigation.densityC'))
    .with('D', () => t('settingsNavigation.densityD'))
    .with('E', () => t('settingsNavigation.densityE'))
    .exhaustive();

/** Sections whose glyphs show what each icon set looks like. */
const SAMPLE_ITEMS = SIDEBAR_NEXT_NAV_ITEMS.filter((item) =>
  ['home', 'mail', 'tasks', 'calendar'].includes(item.id)
);

/**
 * The real density numbers drawn at their own size: a slice of the rail (or of
 * the top bar) with the same icon, label, and spacing.
 */
function DensityExample(props: {
  density: SidebarDensity;
  position: SidebarPosition;
  iconSet: SidebarIconSet;
}) {
  const items = () => SAMPLE_ITEMS.slice(0, props.position === 'top' ? 2 : 3);
  const left = () => LEFT_DENS[props.density];
  const top = () => TOP_DENS[props.density];
  return (
    <span
      aria-hidden="true"
      class="flex h-36 w-full items-center justify-center overflow-hidden rounded-md border border-edge-muted bg-[var(--color-rail-bg)] text-[var(--color-rail-ink)]"
    >
      <Show
        when={props.position === 'top'}
        fallback={
          <span
            class="flex flex-col items-center"
            style={{ width: `${left().width}px`, gap: `${left().gap}px` }}
          >
            <For each={items()}>
              {(item) => (
                <span
                  class="flex w-full flex-col items-center justify-center overflow-hidden"
                  style={{ height: `${left().itemSize}px` }}
                >
                  <NavGlyph
                    icon={item.icon}
                    itemId={item.id}
                    iconSet={props.iconSet}
                    size={left().icon}
                    class=""
                  />
                  <Show when={left().showLabel}>
                    <span
                      class="max-w-full truncate leading-tight"
                      style={{ 'font-size': `${left().labelSize}px` }}
                    >
                      {item.label}
                    </span>
                  </Show>
                </span>
              )}
            </For>
          </span>
        }
      >
        <span class="flex items-center" style={{ height: `${top().height}px` }}>
          <For each={items()}>
            {(item) => (
              <span
                class={cn(
                  'flex items-center justify-center',
                  top().layout === 'stack' && 'flex-col'
                )}
                style={{
                  padding: `0 ${top().paddingX / 2}px`,
                  gap: `${top().gap}px`,
                }}
              >
                <NavGlyph
                  icon={item.icon}
                  itemId={item.id}
                  iconSet={props.iconSet}
                  size={top().icon}
                  class=""
                />
                <Show when={top().showLabel}>
                  <span
                    class="whitespace-nowrap leading-tight"
                    style={{ 'font-size': `${top().labelSize}px` }}
                  >
                    {item.label}
                  </span>
                </Show>
              </span>
            )}
          </For>
        </span>
      </Show>
    </span>
  );
}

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

  const densityName = createUniqueId();
  const [announcement, setAnnouncement] = createSignal('');
  let list: HTMLUListElement | undefined;

  const moveItem = (from: number, to: number) => {
    const count = orderedItems().length;
    if (from <= 0 || to <= 0 || to >= count) return;
    const item = orderedItems()[from];
    reorderSidebarItems(from, to, orderIds());
    setAnnouncement(
      t('settingsNavigation.moved', {
        section: item.label,
        position: to + 1,
        count,
      })
    );
  };

  /** Moves with the keyboard and keeps focus on the section that moved. */
  const moveFromButton = (id: string, from: number, step: 1 | -1) => {
    moveItem(from, from + step);
    // Moving the row in the page drops focus, and at either end the pressed
    // button turns off: take the other one then.
    queueMicrotask(() => {
      const row = list?.querySelector(`[data-nav-order-item="${id}"]`);
      const buttons = Array.from(
        row?.querySelectorAll<HTMLButtonElement>('button[data-nav-move]') ?? []
      );
      const same = buttons.find(
        (button) => button.dataset.navMove === String(step)
      );
      const target = same?.disabled
        ? buttons.find((button) => !button.disabled)
        : same;
      target?.focus();
    });
  };

  return (
    <div
      data-settings-section="navigation-appearance"
      class="flex flex-col gap-6"
    >
      <div class="flex flex-col items-start gap-2">
        <span class="text-sm text-ink">{t('settingsNavigation.position')}</span>
        <Tabs
          aria-label={t('settingsNavigation.positionLabel')}
          options={[
            { value: 'left' as const, label: t('settingsNavigation.left') },
            { value: 'top' as const, label: t('settingsNavigation.top') },
          ]}
          value={prefs().position}
          onChange={setSidebarPosition}
        />
      </div>

      <fieldset class="flex min-w-0 flex-col gap-2">
        <legend class="mb-2 text-sm text-ink">
          {t('settingsNavigation.density')}
        </legend>
        <div class="grid grid-cols-[repeat(auto-fit,minmax(8rem,1fr))] gap-2">
          <For each={DENSITY_OPTIONS}>
            {(option) => (
              <label class="relative flex min-w-0 cursor-pointer flex-col gap-2 rounded-lg border border-edge-muted p-2 text-ink-muted transition-colors hover:bg-hover hover:text-ink has-checked:border-accent/50 has-checked:bg-selected has-checked:text-ink has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-accent">
                <input
                  type="radio"
                  name={densityName}
                  value={option}
                  checked={prefs().density === option}
                  data-nav-density-option={option}
                  class="sr-only"
                  onChange={() => setSidebarDensity(option)}
                />
                <DensityExample
                  density={option}
                  position={prefs().position}
                  iconSet={prefs().iconSet}
                />
                <span class="text-center text-xs">{densityLabel(option)}</span>
              </label>
            )}
          </For>
        </div>
      </fieldset>

      <div class="flex flex-col items-start gap-2">
        <span class="text-sm text-ink">{t('settingsNavigation.icons')}</span>
        <Tabs
          aria-label={t('settingsNavigation.iconsLabel')}
          options={[
            {
              value: 'phosphor' as const,
              label: t('settingsNavigation.iconsRox'),
            },
            {
              value: 'rune' as const,
              label: t('settingsNavigation.iconsRune'),
            },
          ]}
          value={prefs().iconSet}
          onChange={setSidebarIconSet}
        />
        <ul class="flex flex-wrap gap-4 pt-1 text-xs text-ink-muted">
          <For each={SAMPLE_ITEMS}>
            {(item) => (
              <li class="flex items-center gap-1.5">
                <NavGlyph
                  icon={item.icon}
                  itemId={item.id}
                  iconSet={prefs().iconSet}
                  class="size-4"
                />
                {item.label}
              </li>
            )}
          </For>
        </ul>
      </div>

      <div class="flex flex-col gap-2">
        <div class="flex flex-col gap-0.5">
          <span class="text-sm text-ink">{t('settingsNavigation.order')}</span>
          <span class="text-xs text-ink-muted">
            {t('settingsNavigation.orderHint')}
          </span>
        </div>
        <ul
          ref={list}
          aria-label={t('settingsNavigation.order')}
          class="flex flex-col divide-y divide-edge-muted rounded-lg border border-edge-muted"
        >
          <For each={orderedItems()}>
            {(item, index) => {
              const isHome = () => item.id === 'home';
              const isVisible = () => isHome() || !prefs().hidden.has(item.id);
              return (
                <li
                  draggable={!isHome()}
                  data-nav-order-item={item.id}
                  class={cn(
                    'flex items-center justify-between gap-2 px-3 py-1.5 text-sm',
                    !isHome() && 'cursor-grab',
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
                    <span class="w-5 shrink-0 text-right text-xs text-ink-muted tabular-nums">
                      {index() + 1}
                    </span>
                    <NavGlyph
                      icon={item.icon}
                      iconActive={item.iconActive}
                      filled={isVisible()}
                      itemId={item.id}
                      iconSet={prefs().iconSet}
                      class="size-4 text-ink-muted"
                    />
                    <span
                      class={cn(
                        'min-w-0 break-words',
                        isVisible() ? 'text-ink' : 'text-ink-muted'
                      )}
                    >
                      {item.label}
                    </span>
                    <Show when={isHome()}>
                      <span class="text-xs text-ink-muted">
                        {t('settingsNavigation.pinned')}
                      </span>
                    </Show>
                  </div>

                  <div class="flex shrink-0 items-center gap-1">
                    <Show when={!isHome()}>
                      <Button
                        variant="ghost"
                        size="icon-sm"
                        data-nav-move="-1"
                        aria-label={t('settingsNavigation.moveUp', {
                          section: item.label,
                        })}
                        disabled={index() <= 1}
                        onClick={() => moveFromButton(item.id, index(), -1)}
                      >
                        <ArrowUpIcon class="size-3.5" />
                      </Button>
                      <Button
                        variant="ghost"
                        size="icon-sm"
                        data-nav-move="1"
                        aria-label={t('settingsNavigation.moveDown', {
                          section: item.label,
                        })}
                        disabled={index() >= orderedItems().length - 1}
                        onClick={() => moveFromButton(item.id, index(), 1)}
                      >
                        <ArrowDownIcon class="size-3.5" />
                      </Button>
                    </Show>
                    <ToggleSwitch
                      checked={isVisible()}
                      disabled={isHome()}
                      aria-label={t('settingsNavigation.showSection', {
                        section: item.label,
                      })}
                      onChange={(visible) =>
                        setSidebarItemVisible(item.id, visible)
                      }
                    />
                  </div>
                </li>
              );
            }}
          </For>
        </ul>
        <span class="sr-only" aria-live="assertive">
          {announcement()}
        </span>
      </div>
    </div>
  );
};
