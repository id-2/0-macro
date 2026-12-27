import { cn } from '@ui';
import { For, Show } from 'solid-js';
import { MachinesRequestBadge } from '../components/machines-request-badge';
import type { SettingsHubSubTab } from './hub-config';
import { tabIndexForKey } from './tab-keys';

type SettingsHubTabsProps = {
  tabs: readonly SettingsHubSubTab[];
  active: string;
  onSelect: (subTabId: string) => void;
  class?: string;
  compact?: boolean;
  /** Names the strip for assistive tech. */
  label?: string;
  /** The id of the element the chosen tab's page is in. */
  panelId?: string;
};

/**
 * Horizontal tab strip for Variant C settings hubs.
 * Arrow keys, Home and End choose a tab and focus it; phones scroll the strip.
 */
export function SettingsHubTabs(props: SettingsHubTabsProps) {
  const buttons: HTMLButtonElement[] = [];
  const handleKeyDown = (event: KeyboardEvent, index: number) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey)
      return;
    const nextIndex = tabIndexForKey(event.key, index, props.tabs.length);
    const next = nextIndex === undefined ? undefined : props.tabs[nextIndex];
    if (nextIndex === undefined || !next) return;
    event.preventDefault();
    // Only the chosen tab is in the Tab order, so focus moves along with it.
    buttons[nextIndex]?.focus();
    props.onSelect(next.id);
  };

  return (
    <div
      role="tablist"
      aria-label={props.label}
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
              ref={(element) => (buttons[index()] = element)}
              type="button"
              role="tab"
              id={props.panelId && `${props.panelId}-${tab.id}`}
              aria-controls={isActive() ? props.panelId : undefined}
              aria-selected={isActive()}
              tabIndex={isActive() ? 0 : -1}
              data-hub-tab={tab.id}
              onClick={() => props.onSelect(tab.id)}
              onKeyDown={(e) => handleKeyDown(e, index())}
              class={cn(
                'relative inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-lg px-3 py-2.5 text-sm font-medium outline-none transition-colors focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-edge-focus',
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
