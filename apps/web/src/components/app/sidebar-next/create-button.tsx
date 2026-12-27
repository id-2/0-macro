import {
  createMenuOpen,
  setCreateMenuOpen,
} from '@app/features/command/Launcher';
import { APP_TOUR } from '@app/features/command/sidebar/tour';
import { useAnalytics } from '@app/lib/analytics/analytics-context';
import { t } from '@app/lib/i18n';
import { TOKENS } from '@core/hotkey/tokens';
import PlusIcon from '@icon/system/regular/plus.svg';
import { Button, cn } from '@ui';
import { tourTarget } from '@ui/components/Tour';
import { Show } from 'solid-js';
import {
  ACTION_GLYPH_SIZE,
  getLeftDensity,
  getTopDensity,
} from './density-config';
import { NavGlyph } from './nav-glyph';
import type {
  SidebarDensity,
  SidebarIconSet,
  SidebarPosition,
} from './use-sidebar-prefs';

export type SidebarRailCreateButtonProps = {
  density?: SidebarDensity;
  placement?: SidebarPosition;
  iconSet?: SidebarIconSet;
  overhaul?: boolean;
};

/** The rail and keyboard shortcut open the same desktop launcher. */
export const SidebarRailCreateButton = (
  props: SidebarRailCreateButtonProps
) => {
  const analytics = useAnalytics();
  const createMenuTarget = tourTarget(APP_TOUR.createMenu);
  const isTop = () => props.placement === 'top';
  const showOverhaul = () => props.overhaul ?? true;
  const restSize = () =>
    isTop()
      ? Math.max(28, getTopDensity(props.density).height - 12)
      : getLeftDensity(props.density).itemSize;
  const isIconOnly = () => props.density === 'E';

  return (
    <Button
      aria-label={t('nav.create')}
      tooltip={{
        content: t('nav.create'),
        placement: isTop() ? 'bottom' : 'right',
        hotkey: TOKENS.global.createCommand,
      }}
      ref={createMenuTarget}
      variant="ghost"
      size="icon-md"
      aria-haspopup="dialog"
      aria-expanded={createMenuOpen()}
      data-sidebar-next-create=""
      data-create-style={showOverhaul() ? 'outline' : 'legacy'}
      style={
        showOverhaul()
          ? {
              height: `${restSize()}px`,
              'min-width': `${restSize()}px`,
            }
          : undefined
      }
      class={cn(
        'group/create relative shrink-0 items-center justify-center overflow-hidden shadow-none',
        showOverhaul()
          ? [
              'rounded-xl text-[var(--color-rail-ink-muted)]',
              'hover:bg-[var(--color-rail-hover)] hover:text-[var(--color-rail-ink)]',
              'focus-visible:text-[var(--color-rail-ink)]',
              'transition-colors duration-150 motion-reduce:transition-none',
              isTop() ? 'w-auto px-1.5' : 'w-full max-w-full',
            ]
          : 'size-10'
      )}
      onClick={() => {
        if (!createMenuOpen())
          analytics.track('create_menu_open', { from: 'sidebar' });
        setCreateMenuOpen((open) => !open);
      }}
    >
      <span class="flex items-center justify-center gap-1.5">
        {/* The outline marks the one action among the destinations without a
            filled block of colour. The whole button stays the target. */}
        <span
          class={cn(
            'flex items-center justify-center',
            showOverhaul() &&
              'size-7 rounded-lg bg-[var(--color-rail-create-bg)] text-[var(--color-rail-create-ink)] ring-1 ring-inset ring-[var(--color-rail-edge)]'
          )}
        >
          <NavGlyph
            icon={PlusIcon}
            itemId="create"
            iconSet={props.iconSet}
            size={showOverhaul() ? ACTION_GLYPH_SIZE : undefined}
            class="size-5"
          />
        </span>
        <Show when={showOverhaul() && isTop() && !isIconOnly()}>
          <span
            class={cn(
              'max-w-0 overflow-hidden whitespace-nowrap font-medium leading-none opacity-0',
              'transition-[max-width,opacity] duration-200 ease-out',
              'group-hover/create:max-w-[6rem] group-hover/create:opacity-100',
              'group-focus-visible/create:max-w-[6rem] group-focus-visible/create:opacity-100',
              'motion-reduce:transition-none'
            )}
            style={{
              'font-size': `${Math.max(11, getTopDensity(props.density).labelSize)}px`,
            }}
          >
            {t('nav.create')}
          </span>
        </Show>
      </span>
    </Button>
  );
};
