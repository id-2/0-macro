import CalendarPlusIcon from '@icon/system/regular/calendar-plus.svg';
import HashIcon from '@icon/system/regular/hash.svg';
import PhoneCallIcon from '@icon/system/regular/phone-call.svg';
import ScreencastIcon from '@icon/system/regular/screencast.svg';
import SparkleIcon from '@icon/system/regular/sparkle.svg';
import VideoCameraIcon from '@icon/system/regular/video-camera.svg';
import { cn } from '@ui/utils/classname';
import { type Component, For } from 'solid-js';
import { Dynamic } from 'solid-js/web';

type IconComponent = Component<{ class?: string }>;

export type CallsQuickActionId =
  | 'new-meeting'
  | 'join-by-code'
  | 'schedule'
  | 'share-screen'
  | 'ai-summaries'
  | 'telephony';

export type CallsQuickActionItem = {
  id: CallsQuickActionId;
  label: string;
  description: string;
  icon: IconComponent;
  toneClass: string;
  featured?: boolean;
};

export const CALLS_QUICK_ACTIONS: readonly CallsQuickActionItem[] = [
  {
    id: 'new-meeting',
    label: 'Новая встреча',
    description: 'Начать видеозвонок',
    icon: VideoCameraIcon,
    toneClass: 'bg-accent/15 text-accent',
    featured: true,
  },
  {
    id: 'join-by-code',
    label: 'Войти по коду',
    description: 'Подключиться по ID',
    icon: HashIcon,
    toneClass: 'bg-sky-500/12 text-sky-600 dark:text-sky-400',
  },
  {
    id: 'schedule',
    label: 'Запланировать',
    description: 'Создать событие',
    icon: CalendarPlusIcon,
    toneClass: 'bg-emerald-500/12 text-emerald-600 dark:text-emerald-400',
  },
  {
    id: 'share-screen',
    label: 'Показать экран',
    description: 'Трансляция экрана',
    icon: ScreencastIcon,
    toneClass: 'bg-amber-500/12 text-amber-600 dark:text-amber-400',
  },
  {
    id: 'ai-summaries',
    label: 'AI-конспекты',
    description: 'Итоги и задачи',
    icon: SparkleIcon,
    toneClass: 'bg-violet-500/12 text-violet-600 dark:text-violet-400',
  },
  {
    id: 'telephony',
    label: 'Телефония',
    description: 'Исходящий вызов',
    icon: PhoneCallIcon,
    toneClass: 'bg-cyan-500/12 text-cyan-600 dark:text-cyan-400',
  },
] as const;

export type CallsQuickActionsPanelProps = {
  onAction?: (actionId: CallsQuickActionId) => void;
  class?: string;
};

/**
 * Responsive 2-column grid of 6 large quick action tiles for Calls & Meetings.
 */
export function CallsQuickActionsPanel(props: CallsQuickActionsPanelProps) {
  return (
    <section
      aria-label="Быстрые действия звонков"
      data-calls-quick-actions=""
      class={cn('w-full min-w-0', props.class)}
    >
      <div class="grid grid-cols-2 gap-2.5 sm:gap-3">
        <For each={CALLS_QUICK_ACTIONS}>
          {(item) => (
            <button
              type="button"
              data-calls-quick-action={item.id}
              onClick={() => props.onAction?.(item.id)}
              class={cn(
                'group flex min-h-[84px] flex-col items-start justify-between gap-2.5 rounded-2xl border p-3.5 text-left transition-all',
                'hover:-translate-y-0.5 hover:border-edge hover:bg-panel-hover hover:shadow-sm',
                'focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent',
                item.featured
                  ? 'border-accent/30 bg-accent/6 dark:bg-accent/10'
                  : 'border-edge-muted bg-panel'
              )}
            >
              <span
                class={cn(
                  'inline-flex size-9 shrink-0 items-center justify-center rounded-xl transition-transform group-hover:scale-105',
                  item.toneClass
                )}
              >
                <Dynamic component={item.icon} class="size-4.5" />
              </span>
              <div class="min-w-0 w-full">
                <div class="truncate text-sm font-semibold leading-tight text-ink">
                  {item.label}
                </div>
                <div class="mt-0.5 truncate text-xs text-ink-muted">
                  {item.description}
                </div>
              </div>
            </button>
          )}
        </For>
      </div>
    </section>
  );
}
