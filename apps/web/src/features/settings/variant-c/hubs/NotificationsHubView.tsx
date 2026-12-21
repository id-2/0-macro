import { cn } from '@ui';
import { createSignal, For, Match, Switch } from 'solid-js';
import { Notifications } from '../../Notifications';
import { getVisibleSubTabs } from '../hub-config';
import { SettingsHubTabs } from '../SettingsHubTabs';

type NotificationPreset = 'important' | 'mentions' | 'focus' | 'custom';

const PRESETS: readonly { id: NotificationPreset; label: string }[] = [
  { id: 'important', label: 'Всё важное' },
  { id: 'mentions', label: 'Только @упоминания и DM' },
  { id: 'focus', label: 'Фокус (только звонки)' },
  { id: 'custom', label: 'Свой' },
];

type NotificationsHubViewProps = {
  subTab: string;
  onSubTabChange: (subTab: string) => void;
};

/** Hub 3 · Уведомления: пресет-бар + 3 вкладки поверх полного Notifications. */
export function NotificationsHubView(props: NotificationsHubViewProps) {
  const [preset, setPreset] = createSignal<NotificationPreset>('important');
  const tabs = () => getVisibleSubTabs('notifications');

  return (
    <div class="flex h-full min-h-0 flex-col bg-panel">
      <SettingsHubTabs
        tabs={tabs()}
        active={props.subTab}
        onSelect={props.onSubTabChange}
      />
      <div class="flex flex-wrap items-center gap-2 border-b border-edge-muted bg-panel px-12 py-2.5 @max-[480px]/settings-page:px-4">
        <span class="text-xs font-medium text-ink-muted">Быстрый пресет:</span>
        <For each={PRESETS}>
          {(item) => {
            const active = () => preset() === item.id;
            return (
              <button
                type="button"
                aria-pressed={active()}
                onClick={() => setPreset(item.id)}
                class={cn(
                  'rounded-full border px-3 py-1 text-xs font-medium transition-colors',
                  active()
                    ? 'border-accent bg-accent-bg text-accent'
                    : 'border-edge-muted bg-surface text-ink-muted hover:text-ink'
                )}
              >
                {item.label}
              </button>
            );
          }}
        </For>
      </div>
      <div class="min-h-0 flex-1 overflow-hidden">
        <Switch fallback={<Notifications />}>
          <Match when={props.subTab === 'delivery'}>
            <Notifications />
          </Match>
          <Match when={props.subTab === 'matrix'}>
            <Notifications />
          </Match>
          <Match when={props.subTab === 'muted'}>
            <Notifications />
          </Match>
        </Switch>
      </div>
    </div>
  );
}
