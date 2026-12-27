import { cn } from '@ui';
import { type Component, For, type JSX, Show } from 'solid-js';
import { Dynamic } from 'solid-js/web';
import { SectionMotion } from '../SectionMotion';
import { getRuneGlyph, type RuneGlyphPath } from './rune-glyphs';
import type { SidebarIconSet } from './use-sidebar-prefs';

/** Any SVG component — the rail uses the original Macro icon family. */
export type NavIcon = Component<JSX.SvgSVGAttributes<SVGSVGElement>>;

const SWAP = 'absolute inset-0 size-full';

const RunePathsSvg = (props: {
  paths: readonly RuneGlyphPath[];
  class?: string;
}) => (
  <svg
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.75"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    class={props.class}
  >
    <For each={props.paths}>
      {(path) => (
        <path
          d={path.d}
          fill={path.hasFill ? 'currentColor' : 'none'}
          stroke={path.hasStroke ? 'currentColor' : 'none'}
        />
      )}
    </For>
  </svg>
);

/**
 * A nav glyph, instantly switching to a filled counterpart when active.
 *
 * Both weights are stacked in the same square box and swapped by opacity
 * alone, so neither reflows its button and the outline glyph does not blink out
 * before the filled one arrives. Both glyphs inherit currentColor from their
 * button, and share the same viewBox and optical center.
 */
export const NavGlyph = (props: {
  icon: NavIcon;
  /** Filled counterpart of `icon`. Omit to keep one glyph in every state. */
  iconActive?: NavIcon;
  /** Shows `iconActive` immediately. Ignored when there isn't one. */
  filled?: boolean;
  /** Sizes the box and, with it, both glyphs — e.g. `size-5`. */
  class: string;
  /** Optional inline pixel size override for density presets. */
  size?: number;
  /** Optional nav item slot id for Rune Icons lookup. */
  itemId?: string;
  /** Icon family preference (`phosphor` default, or `rune`). */
  iconSet?: SidebarIconSet;
}) => {
  const runeEntry = () =>
    props.iconSet === 'rune' && props.itemId
      ? getRuneGlyph(props.itemId)
      : undefined;

  return (
    <div
      data-icon-set={runeEntry() ? 'rune' : 'phosphor'}
      class={cn(
        'pointer-events-none relative flex shrink-0 items-center justify-center',
        props.class
      )}
      style={
        props.size
          ? { width: `${props.size}px`, height: `${props.size}px` }
          : undefined
      }
    >
      <SectionMotion id={props.itemId}>
        <Show
          when={runeEntry()}
          fallback={
            <Show
              when={props.iconActive}
              fallback={<Dynamic component={props.icon} class="size-full" />}
            >
              {(iconActive) => (
                <>
                  <Dynamic
                    component={props.icon}
                    aria-hidden="true"
                    class={cn(SWAP, props.filled ? 'opacity-0' : 'opacity-100')}
                  />
                  <Dynamic
                    component={iconActive()}
                    aria-hidden="true"
                    class={cn(SWAP, props.filled ? 'opacity-100' : 'opacity-0')}
                  />
                </>
              )}
            </Show>
          }
        >
          {(entry) => (
            <>
              <RunePathsSvg
                paths={entry().normal}
                class={cn(SWAP, props.filled ? 'opacity-0' : 'opacity-100')}
              />
              <RunePathsSvg
                paths={entry().fill}
                class={cn(SWAP, props.filled ? 'opacity-100' : 'opacity-0')}
              />
            </>
          )}
        </Show>
      </SectionMotion>
    </div>
  );
};
