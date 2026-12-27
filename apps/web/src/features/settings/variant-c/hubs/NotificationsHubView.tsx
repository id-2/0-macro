import { useFeatureFlag } from '@app/lib/analytics/posthog';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { enableAgentNotifications } from '@core/constant/featureFlags';
import { fireAndForget } from '@core/util/fireAndForget';
import {
  BLOCKABLE_NOTIFICATION_EVENT_TYPES,
  listedNotificationEvents,
  NOTIFICATION_EVENT_GROUPS,
} from '@notifications/notification-event-catalog';
import { useRoxComputersRollout } from '@queries/computers/computers';
import { queryReadyGate } from '@queries/gate';
import {
  useBatchSetNotificationTypesMutation,
  useNotificationTypePreferencesQuery,
} from '@queries/notification/type-preferences';
import { cn } from '@ui';
import { Skeleton } from '@ui/components/Skeleton';
import { createMemo, createSignal, For, Show } from 'solid-js';
import { match } from 'ts-pattern';
import { Notifications } from '../../Notifications';
import { getVisibleSubTabs } from '../hub-config';
import { SettingsHubTabs } from '../SettingsHubTabs';

type AppliedPreset = 'important' | 'mentions' | 'focus';
type NotificationPreset = AppliedPreset | 'custom';

const APPLIED_PRESETS: readonly AppliedPreset[] = [
  'important',
  'mentions',
  'focus',
];

const PRESET_CHIP =
  'inline-flex min-h-7 items-center rounded-full border px-3 text-xs transition-colors touch:min-h-11';
const PRESET_CHIP_ACTIVE = 'border-accent/50 bg-selected text-ink';

const presetLabel = (preset: NotificationPreset): string =>
  match(preset)
    .with('important', () => t('settingsNav.presetImportant'))
    .with('mentions', () => t('settingsNav.presetMentions'))
    .with('focus', () => t('settingsNav.presetFocus'))
    .with('custom', () => t('settingsNav.presetCustom'))
    .exhaustive();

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

function disabledSetForPreset(preset: AppliedPreset): Set<string> {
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

type PresetChange = { type: string; enabled: boolean };

function changesTo(
  current: Set<string>,
  targetDisabled: Set<string>
): PresetChange[] {
  return BLOCKABLE_NOTIFICATION_EVENT_TYPES.filter(
    (type) => targetDisabled.has(type) !== current.has(type)
  ).map((type) => ({ type, enabled: !targetDisabled.has(type) }));
}

type NotificationsHubViewProps = {
  subTab: string;
  onSubTabChange: (subTab: string) => void;
};

/** Hub 3 · Notifications: 3 scoped sub-tabs, with presets over the events. */
export function NotificationsHubView(props: NotificationsHubViewProps) {
  const tabs = () => getVisibleSubTabs('notifications');
  const section = (): 'delivery' | 'matrix' | 'muted' =>
    props.subTab === 'delivery' || props.subTab === 'muted'
      ? props.subTab
      : 'matrix';

  return (
    <div class="flex h-full min-h-0 flex-col bg-panel">
      <SettingsHubTabs
        tabs={tabs()}
        active={props.subTab}
        onSelect={props.onSubTabChange}
      />
      <Show when={section() === 'matrix'}>
        <PresetBar />
      </Show>
      <div class="min-h-0 flex-1 overflow-hidden">
        <Notifications section={section()} />
      </div>
    </div>
  );
}

/** Ready-made sets of events, what each covers, and a way back. */
function PresetBar() {
  const preferencesQuery = useNotificationTypePreferencesQuery();
  const batchSetTypes = useBatchSetNotificationTypesMutation();
  const agentNotifications = useFeatureFlag(enableAgentNotifications);
  const computers = useRoxComputersRollout();
  const [pendingPreset, setPendingPreset] = createSignal<AppliedPreset>();
  // The preset under the pointer or focus, described before it is applied.
  const [considered, setConsidered] = createSignal<AppliedPreset>();
  const [applied, setApplied] = createSignal<{
    before: Set<string>;
    after: Set<string>;
    changes: PresetChange[];
  }>();

  const prefsReady = () =>
    !preferencesQuery.isError && queryReadyGate(preferencesQuery);

  // Counts cover only the events the page lists, so they match its switches.
  const listed = createMemo(
    () =>
      new Set(
        NOTIFICATION_EVENT_GROUPS.flatMap((group) =>
          listedNotificationEvents(group, {
            agentNotifications: agentNotifications().enabled,
            macroComputers: computers().enabled,
          }).map((event) => event.type)
        )
      )
  );
  const enabledCount = (disabled: Set<string>) =>
    [...listed()].filter((type) => !disabled.has(type)).length;
  const countChanges = (changes: PresetChange[]) => {
    const visible = changes.filter((change) => listed().has(change.type));
    const on = visible.filter((change) => change.enabled).length;
    return { on, off: visible.length - on };
  };

  const currentDisabled = createMemo(() => {
    const raw =
      !preferencesQuery.isError && queryReadyGate(preferencesQuery)
        ? preferencesQuery.data.disabled_types
        : [];
    const blockable = new Set(BLOCKABLE_NOTIFICATION_EVENT_TYPES);
    return new Set(raw.filter((type) => blockable.has(type)));
  });

  const activePreset = createMemo<NotificationPreset>(
    () =>
      APPLIED_PRESETS.find((preset) =>
        setsEqual(currentDisabled(), disabledSetForPreset(preset))
      ) ?? 'custom'
  );

  // Undo makes sense only while the events are still as the preset left them.
  const undoable = () => {
    const last = applied();
    return last && setsEqual(currentDisabled(), last.after) ? last : undefined;
  };

  const applyPreset = async (preset: AppliedPreset) => {
    if (!prefsReady() || pendingPreset()) return;
    const before = currentDisabled();
    const after = disabledSetForPreset(preset);
    const changes = changesTo(before, after);
    if (changes.length === 0) return;
    setPendingPreset(preset);
    setConsidered(undefined);
    try {
      await batchSetTypes.mutateAsync(changes);
      setApplied({ before, after, changes });
    } catch {
      toast.failure(t('settingsNav.presetApplyFailed'));
    } finally {
      setPendingPreset(undefined);
    }
  };

  const undo = async () => {
    const last = undoable();
    if (!last || batchSetTypes.isPending) return;
    try {
      await batchSetTypes.mutateAsync(changesTo(last.after, last.before));
      setApplied(undefined);
      toast.success(t('settingsNotifications.presetUndone'));
    } catch {
      toast.failure(t('settingsNav.presetApplyFailed'));
    }
  };

  const scopeText = (preset: NotificationPreset) =>
    match(preset)
      .with('important', () => t('settingsNotifications.presetScopeImportant'))
      .with('mentions', (id) =>
        t('settingsNotifications.presetScope', {
          count: enabledCount(disabledSetForPreset(id)),
          total: listed().size,
          what: t('settingsNotifications.presetWhatMentions'),
        })
      )
      .with('focus', (id) =>
        t('settingsNotifications.presetScope', {
          count: enabledCount(disabledSetForPreset(id)),
          total: listed().size,
          what: t('settingsNotifications.presetWhatFocus'),
        })
      )
      .with('custom', () =>
        t('settingsNotifications.presetScopeCustom', {
          count: enabledCount(currentDisabled()),
          total: listed().size,
        })
      )
      .exhaustive();

  const changeText = (preset: AppliedPreset) => {
    const counts = countChanges(
      changesTo(currentDisabled(), disabledSetForPreset(preset))
    );
    return counts.on + counts.off === 0
      ? t('settingsNotifications.presetNoChange')
      : t('settingsNotifications.presetPreviewChange', counts);
  };

  return (
    <Show when={!preferencesQuery.isError}>
      <div class="flex flex-col gap-1.5 border-b border-edge-muted bg-panel px-12 py-2.5 @max-[480px]/settings-page:px-4 touch:px-4">
        <div
          role="group"
          aria-label={t('settingsNav.presetLabel')}
          class="flex flex-wrap items-center gap-2"
        >
          <span aria-hidden="true" class="text-xs text-ink-muted">
            {t('settingsNav.presetLabel')}
          </span>
          <Show
            when={prefsReady()}
            fallback={
              <Skeleton.Root label={t('settingsNotifications.presetsLoading')}>
                <Skeleton.Box radius="full" class="h-7 w-72 max-w-full" />
              </Skeleton.Root>
            }
          >
            <For each={APPLIED_PRESETS}>
              {(preset) => (
                <button
                  type="button"
                  aria-pressed={activePreset() === preset}
                  disabled={pendingPreset() !== undefined}
                  data-notification-preset={preset}
                  aria-describedby="notification-preset-scope"
                  onPointerEnter={() => setConsidered(preset)}
                  onPointerLeave={() => setConsidered(undefined)}
                  onFocus={() => setConsidered(preset)}
                  onBlur={() => setConsidered(undefined)}
                  onClick={() =>
                    fireAndForget(applyPreset(preset), 'notification-preset')
                  }
                  class={cn(
                    PRESET_CHIP,
                    'outline-none focus-visible:ring-2 focus-visible:ring-accent/40 disabled:opacity-50',
                    activePreset() === preset
                      ? PRESET_CHIP_ACTIVE
                      : 'border-edge-muted bg-surface text-ink-muted hover:bg-hover hover:text-ink'
                  )}
                >
                  {presetLabel(preset)}
                </button>
              )}
            </For>
            <Show when={activePreset() === 'custom'}>
              <span
                data-notification-preset="custom"
                class={cn(PRESET_CHIP, PRESET_CHIP_ACTIVE)}
              >
                {presetLabel('custom')}
              </span>
            </Show>
          </Show>
        </div>
        <Show when={prefsReady()}>
          <p
            id="notification-preset-scope"
            aria-live="polite"
            class="min-h-8 text-xs leading-4 text-ink-muted"
          >
            <Show
              when={considered()}
              fallback={
                <Show when={undoable()} fallback={scopeText(activePreset())}>
                  {(last) => (
                    <>
                      {t(
                        'settingsNotifications.presetApplied',
                        countChanges(last().changes)
                      )}{' '}
                      <button
                        type="button"
                        class="rounded-sm text-accent-ink underline underline-offset-2 outline-none hover:text-ink focus-visible:ring-2 focus-visible:ring-accent/40 disabled:opacity-50"
                        disabled={batchSetTypes.isPending}
                        onClick={() =>
                          fireAndForget(undo(), 'notification-preset')
                        }
                      >
                        {t('settingsNotifications.presetUndo')}
                      </button>
                    </>
                  )}
                </Show>
              }
            >
              {(preset) => (
                <>
                  {scopeText(preset())}. {changeText(preset())}.
                </>
              )}
            </Show>
            <br />
            {t('settingsNotifications.presetInboxNote')}
          </p>
        </Show>
      </div>
    </Show>
  );
}
