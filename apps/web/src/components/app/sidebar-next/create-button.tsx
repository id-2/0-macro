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
import { getLeftDensity, getTopDensity } from './density-config';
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
  const iconSize = () =>
    isTop()
      ? getTopDensity(props.density).icon
      : getLeftDensity(props.density).icon;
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
      data-create-style={showOverhaul() ? 'v2-v5' : 'legacy'}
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
              'rounded-xl bg-[var(--color-rail-create-bg)] text-[var(--color-rail-create-ink)]',
              'hover:rounded-full hover:bg-[var(--color-rail-create-bg)] hover:text-[var(--color-rail-create-ink)] hover:px-2.5',
              'focus-visible:rounded-full focus-visible:px-2.5',
              'transition-[border-radius,padding,transform] duration-200 ease-[cubic-bezier(0.34,1.56,0.64,1)]',
              'active:scale-[0.92] motion-reduce:transition-none motion-reduce:active:scale-100',
              isTop() ? 'w-auto' : 'w-full max-w-full',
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
        <NavGlyph
          icon={PlusIcon}
          itemId="create"
          iconSet={props.iconSet}
          size={showOverhaul() ? iconSize() : undefined}
          class="size-5"
        />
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
