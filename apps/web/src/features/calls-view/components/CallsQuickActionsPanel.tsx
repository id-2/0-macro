import { type TranslationKey, t } from '@app/lib/i18n';
import CalendarPlusIcon from '@icon/system/regular/calendar-plus.svg';
import LinkIcon from '@icon/system/regular/link.svg';
import PhoneXIcon from '@icon/system/regular/phone-x.svg';
import VideoCameraIcon from '@icon/system/regular/video-camera.svg';
import { cn } from '@ui/utils/classname';
import { type Component, For } from 'solid-js';
import { Dynamic } from 'solid-js/web';

/** Every action has a real destination; do not add a tile without one. */
export type CallsQuickActionId =
  | 'new-meeting'
  | 'schedule'
  | 'call-links'
  | 'missed';

type CallsQuickActionItem = {
  id: CallsQuickActionId;
  label: TranslationKey;
  description: TranslationKey;
  icon: Component<{ class?: string }>;
  featured?: boolean;
};

export const CALLS_QUICK_ACTIONS: readonly CallsQuickActionItem[] = [
  {
    id: 'new-meeting',
    label: 'callsView.newMeeting',
    description: 'callsView.newMeetingDescription',
    icon: VideoCameraIcon,
    featured: true,
  },
  {
    id: 'schedule',
    label: 'callsView.schedule',
    description: 'callsView.scheduleDescription',
    icon: CalendarPlusIcon,
  },
  {
    id: 'call-links',
    label: 'callsView.callLinks',
    description: 'callsView.callLinksDescription',
    icon: LinkIcon,
  },
  {
    id: 'missed',
    label: 'callsView.missed',
    description: 'callsView.missedDescription',
    icon: PhoneXIcon,
  },
];

/** The Calls list's quick actions. Labels wrap, so none is cut short. */
export function CallsQuickActionsPanel(props: {
  onAction: (actionId: CallsQuickActionId) => void;
}) {
  return (
    <section
      aria-label={t('callsView.quickActions')}
      data-calls-quick-actions=""
      class="w-full min-w-0"
    >
      <div class="grid grid-cols-2 gap-2">
        <For each={CALLS_QUICK_ACTIONS}>
          {(item) => (
            <button
              type="button"
              data-calls-quick-action={item.id}
              onClick={() => props.onAction(item.id)}
              class={cn(
                'flex min-h-21 flex-col items-start gap-2 rounded-xl border p-3 text-left transition-colors motion-reduce:transition-none',
                'hover:border-edge hover:bg-hover active:bg-active',
                'outline-none focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-offset-2 focus-visible:outline-edge-focus',
                item.featured
                  ? 'border-accent/30 bg-accent/6'
                  : 'border-edge-muted bg-panel'
              )}
            >
              <span
                aria-hidden="true"
                class={cn(
                  'inline-flex size-8 shrink-0 items-center justify-center rounded-lg',
                  item.featured
                    ? 'bg-accent/12 text-accent'
                    : 'bg-ink/8 text-ink-muted'
                )}
              >
                <Dynamic component={item.icon} class="size-4" />
              </span>
              <span class="w-full min-w-0 wrap-break-word">
                <span class="block text-sm font-semibold text-ink">
                  {t(item.label)}
                </span>
                <span class="mt-0.5 block text-xs text-ink-muted">
                  {t(item.description)}
                </span>
              </span>
            </button>
          )}
        </For>
      </div>
    </section>
  );
}
