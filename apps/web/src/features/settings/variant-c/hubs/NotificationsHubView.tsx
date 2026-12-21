import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import { BLOCKABLE_NOTIFICATION_EVENT_TYPES } from '@notifications/notification-event-catalog';
import { queryReadyGate } from '@queries/gate';
import {
  useBatchSetNotificationTypesMutation,
  useNotificationTypePreferencesQuery,
} from '@queries/notification/type-preferences';
import { cn } from '@ui';
import { createMemo, createSignal, For } from 'solid-js';
import { Notifications } from '../../Notifications';
import { getVisibleSubTabs } from '../hub-config';
import { SettingsHubTabs } from '../SettingsHubTabs';

type NotificationPreset = 'important' | 'mentions' | 'focus' | 'custom';

const PRESETS: readonly { id: NotificationPreset; readonly label: string }[] = [
  {
    id: 'important',
    get label() {
      return t('settingsNav.presetImportant');
    },
  },
  {
    id: 'mentions',
    get label() {
      return t('settingsNav.presetMentions');
    },
  },
  {
    id: 'focus',
    get label() {
      return t('settingsNav.presetFocus');
    },
  },
  {
    id: 'custom',
    get label() {
      return t('settingsNav.presetCustom');
    },
  },
];

const MENTIONS_ENABLED_TYPES = new Set<string>([
  'channel_mention',
  'document_mention',
  'mentioned_in_document_comment',
  'agent_session_mentioned',
  'agent_session_waiting_for_input',
  'github_pr_mention',
  'github_review_requested',
  'entity_access_requested',
  'channel_access_requested',
  'calendar_event_join_request',
  'password_access_requested',
  'task_assigned',
  'calendar_event_reminder',
]);

const FOCUS_ENABLED_TYPES = new Set<string>([
  'calendar_event_reminder',
  'calendar_event_join_request',
]);

function disabledSetForPreset(
  preset: Exclude<NotificationPreset, 'custom'>
): Set<string> {
  if (preset === 'important') return new Set();
  const enabled =
    preset === 'mentions' ? MENTIONS_ENABLED_TYPES : FOCUS_ENABLED_TYPES;
  return new Set(
    BLOCKABLE_NOTIFICATION_EVENT_TYPES.filter((type) => !enabled.has(type))
  );
}

function setsEqual(a: Set<string>, b: Set<string>): boolean {
  if (a.size !== b.size) return false;
  for (const item of a) {
    if (!b.has(item)) return false;
  }
  return true;
}

type NotificationsHubViewProps = {
  subTab: string;
  onSubTabChange: (subTab: string) => void;
};

/** Hub 3 · Notifications: preset bar + 3 scoped sub-tabs over Notifications. */
export function NotificationsHubView(props: NotificationsHubViewProps) {
  const preferencesQuery = useNotificationTypePreferencesQuery();
  const batchSetTypes = useBatchSetNotificationTypesMutation();
  const [pendingPreset, setPendingPreset] = createSignal<NotificationPreset>();
  const tabs = () => getVisibleSubTabs('notifications');

  const prefsReady = () =>
    !preferencesQuery.isError && queryReadyGate(preferencesQuery);

  const currentDisabled = createMemo(() => {
    const raw =
      !preferencesQuery.isError && queryReadyGate(preferencesQuery)
        ? preferencesQuery.data.disabled_types
        : [];
    const blockable = new Set(BLOCKABLE_NOTIFICATION_EVENT_TYPES);
    return new Set(raw.filter((type) => blockable.has(type)));
  });

  const activePreset = createMemo<NotificationPreset>(() => {
    if (!prefsReady()) return 'custom';
    const disabled = currentDisabled();
    if (setsEqual(disabled, disabledSetForPreset('important')))
      return 'important';
    if (setsEqual(disabled, disabledSetForPreset('mentions')))
      return 'mentions';
    if (setsEqual(disabled, disabledSetForPreset('focus'))) return 'focus';
    return 'custom';
  });

  const applyPreset = async (preset: NotificationPreset) => {
    if (preset === 'custom') {
      props.onSubTabChange('matrix');
      return;
    }
    if (!prefsReady() || pendingPreset()) return;
    const targetDisabled = disabledSetForPreset(preset);
    const current = currentDisabled();
    const changes: { type: string; enabled: boolean }[] = [];
    for (const type of BLOCKABLE_NOTIFICATION_EVENT_TYPES) {
      const shouldDisable = targetDisabled.has(type);
      const isDisabled = current.has(type);
      if (shouldDisable !== isDisabled) {
        changes.push({ type, enabled: !shouldDisable });
      }
    }
    if (changes.length === 0) return;
    setPendingPreset(preset);
    try {
      await batchSetTypes.mutateAsync(changes);
    } catch {
      toast.failure(t('settingsNav.presetApplyFailed'));
    } finally {
      setPendingPreset(undefined);
    }
  };

  const section = (): 'delivery' | 'matrix' | 'muted' =>
    props.subTab === 'delivery' ||
    props.subTab === 'matrix' ||
    props.subTab === 'muted'
      ? props.subTab
      : 'matrix';

  return (
    <div class="flex h-full min-h-0 flex-col bg-panel">
      <SettingsHubTabs
        tabs={tabs()}
        active={props.subTab}
        onSelect={props.onSubTabChange}
      />
      <div class="flex flex-wrap items-center gap-2 border-b border-edge-muted bg-panel px-12 py-2.5 @max-[480px]/settings-page:px-4">
        <span class="text-xs font-medium text-ink-muted">
          {t('settingsNav.presetLabel')}
        </span>
        <For each={PRESETS}>
          {(item) => {
            const active = () => activePreset() === item.id;
            const disabled = () =>
              item.id !== 'custom' &&
              (!prefsReady() || pendingPreset() !== undefined);
            return (
              <button
                type="button"
                aria-pressed={active()}
                disabled={disabled()}
                data-notification-preset={item.id}
                onClick={() =>
                  fireAndForget(applyPreset(item.id), 'notification-preset')
                }
                class={cn(
                  'rounded-full border px-3 py-1 text-xs font-medium transition-colors disabled:opacity-50',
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
        <Notifications section={section()} />
      </div>
    </div>
  );
}
