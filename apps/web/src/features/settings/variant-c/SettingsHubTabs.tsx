import { cn } from '@ui';
import { For, Show } from 'solid-js';
import { MachinesRequestBadge } from '../components/machines-request-badge';
import type { SettingsHubSubTab } from './hub-config';

type SettingsHubTabsProps = {
  tabs: readonly SettingsHubSubTab[];
  active: string;
  onSelect: (subTabId: string) => void;
  class?: string;
  compact?: boolean;
};

/**
 * Horizontal tab strip for Variant C settings hubs.
 * Supports keyboard ArrowLeft/ArrowRight navigation and horizontal scrolling on mobile.
 */
export function SettingsHubTabs(props: SettingsHubTabsProps) {
  const handleKeyDown = (event: KeyboardEvent, index: number) => {
    if (event.key !== 'ArrowRight' && event.key !== 'ArrowLeft') return;
    event.preventDefault();
    const delta = event.key === 'ArrowRight' ? 1 : -1;
    const nextIndex = (index + delta + props.tabs.length) % props.tabs.length;
    const next = props.tabs[nextIndex];
    if (next) props.onSelect(next.id);
  };

  return (
    <div
      role="tablist"
      class={cn(
        'flex items-center gap-1 overflow-x-auto border-b border-edge-muted px-12 pt-1 @max-[480px]/settings-page:px-4 touch:px-4',
        props.compact && 'px-3 pt-0.5',
        props.class
      )}
    >
      <For each={props.tabs}>
        {(tab, index) => {
          const isActive = () => props.active === tab.id;
          return (
            <button
              type="button"
              role="tab"
              aria-selected={isActive()}
              tabIndex={isActive() ? 0 : -1}
              data-hub-tab={tab.id}
              onClick={() => props.onSelect(tab.id)}
              onKeyDown={(e) => handleKeyDown(e, index())}
              class={cn(
                'relative inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap px-3 py-2.5 text-sm font-medium outline-none transition-colors',
                isActive()
                  ? 'text-ink after:absolute after:inset-x-2 after:bottom-0 after:h-0.5 after:rounded-full after:bg-accent'
                  : 'text-ink-muted hover:text-ink focus-visible:text-ink'
              )}
            >
              <span>{tab.label}</span>
              <Show when={tab.showBadge === 'machines'}>
                <MachinesRequestBadge />
              </Show>
            </button>
          );
        }}
      </For>
    </div>
  );
}
