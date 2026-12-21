import { requestSearchFocus } from '@app/features/next-soup/soup-view/search-controllers';
import { useAnalytics } from '@app/lib/analytics/analytics-context';
import { t } from '@app/lib/i18n';
import { globalSplitManager } from '@app/signal/splitLayout';
import { navigateToSidebarView } from '@components/app/app-sidebar/sidebar';
import { TOKENS } from '@core/hotkey/tokens';
import MagnifyingGlassIcon from '@icon/system/regular/magnifying-glass.svg';
import { Button, cn } from '@ui';
import { Show } from 'solid-js';
import { useSplitLayout } from '../split-layout/layout';
import { getLeftDensity, getTopDensity } from './density-config';
import { NavGlyph } from './nav-glyph';
import type {
  SidebarDensity,
  SidebarIconSet,
  SidebarPosition,
} from './use-sidebar-prefs';

export type SearchRailButtonProps = {
  density?: SidebarDensity;
  placement?: SidebarPosition;
  iconSet?: SidebarIconSet;
  overhaul?: boolean;
};

/** Opens Search from the compact rail; Shift+click opens it in a new split. */
export const SearchRailButton = (props: SearchRailButtonProps) => {
  const analytics = useAnalytics();
  const { openWithSplit } = useSplitLayout();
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

  const openSearch = (newSplit: boolean) => {
    analytics.track('sidebar_click', { view: 'search' });

    let split = globalSplitManager()?.activeSplit();
    const content = split?.content();

    if (
      !newSplit &&
      split &&
      content?.type === 'component' &&
      content.id === 'search'
    ) {
      requestSearchFocus(split.id);
      globalSplitManager()?.returnFocus();
      return;
    }

    split = navigateToSidebarView({
      viewId: 'search',
      shiftKey: newSplit,
      openWithSplit,
      referredFrom: 'sidebar',
      onApplied: () => {
        const active = globalSplitManager()?.activeSplit();
        if (active?.content().id === 'search') requestSearchFocus(active.id);
      },
    });
    if (split) requestSearchFocus(split.id);
    globalSplitManager()?.returnFocus();
  };

  return (
    <Button
      aria-label={t('nav.search')}
      size="icon-md"
      variant="ghost"
      tooltip={{
        content: t('nav.search'),
        placement: isTop() ? 'bottom' : 'right',
        hotkey: TOKENS.sidebar.goTo.search,
      }}
      data-sidebar-next-search=""
      data-search-style={showOverhaul() ? 'v2-v5' : 'legacy'}
      style={
        showOverhaul()
          ? {
              height: `${restSize()}px`,
              'min-width': `${restSize()}px`,
            }
          : undefined
      }
      class={cn(
        'group/search relative shrink-0 items-center justify-center overflow-hidden shadow-none',
        showOverhaul()
          ? [
              'rounded-xl bg-[var(--color-rail-hover)]/60 text-[var(--color-rail-ink-muted)]',
              'hover:rounded-full hover:bg-[var(--color-rail-hover)] hover:text-[var(--color-rail-ink)] hover:px-2.5',
              'focus-visible:rounded-full focus-visible:text-[var(--color-rail-ink)] focus-visible:px-2.5',
              'transition-[border-radius,padding,transform,color,background-color] duration-200 ease-[cubic-bezier(0.34,1.56,0.64,1)]',
              'active:scale-[0.92] motion-reduce:transition-none motion-reduce:active:scale-100',
              isTop() ? 'w-auto' : 'w-full max-w-full',
            ]
          : 'size-10 rounded-xl'
      )}
      onClick={(event: MouseEvent) => openSearch(event.shiftKey)}
    >
      <span class="flex items-center justify-center gap-1.5">
        <NavGlyph
          icon={MagnifyingGlassIcon}
          itemId="search"
          iconSet={props.iconSet}
          size={showOverhaul() ? iconSize() : undefined}
          class="size-5"
        />
        <Show when={showOverhaul() && isTop() && !isIconOnly()}>
          <span
            class={cn(
              'max-w-0 overflow-hidden whitespace-nowrap font-medium leading-none opacity-0',
              'transition-[max-width,opacity] duration-200 ease-out',
              'group-hover/search:max-w-[6rem] group-hover/search:opacity-100',
              'group-focus-visible/search:max-w-[6rem] group-focus-visible/search:opacity-100',
              'motion-reduce:transition-none'
            )}
            style={{
              'font-size': `${Math.max(11, getTopDensity(props.density).labelSize)}px`,
            }}
          >
            {t('nav.search')}
          </span>
        </Show>
      </span>
    </Button>
  );
};
