import { useOptionalSplitRouter } from '@app/lib/split-router';
import { fireAndForget } from '@core/util/fireAndForget';
import { useNavigate } from '@solidjs/router';
import { Button, cn } from '@ui';
import { For, Match, Show, Switch } from 'solid-js';

export type CalendarMode = 'calendar' | 'rooms' | 'slots';

export const CALENDAR_MODE_TABS: readonly {
  readonly id: CalendarMode;
  readonly label: string;
}[] = [
  { id: 'calendar', label: 'Календарь' },
  { id: 'rooms', label: 'Переговорки' },
  { id: 'slots', label: 'Слоты записи' },
];

export interface CalendarModeTabsProps {
  activeMode: CalendarMode;
  onChange: (mode: CalendarMode) => void;
  class?: string;
}

/**
 * Compact header tabs for switching between Calendar, Meeting Rooms, and Booking Slots.
 */
export function CalendarModeTabs(props: CalendarModeTabsProps) {
  return (
    <div
      role="tablist"
      aria-label="Режимы календаря"
      data-testid="calendar-mode-tabs"
      class={cn(
        'flex max-w-full shrink-0 items-center gap-0.5 overflow-x-auto rounded-lg border border-edge bg-surface p-0.5',
        props.class
      )}
    >
      <For each={CALENDAR_MODE_TABS}>
        {(tab) => {
          const isActive = () => props.activeMode === tab.id;
          return (
            <button
              type="button"
              role="tab"
              aria-selected={isActive()}
              data-testid={`calendar-mode-tab-${tab.id}`}
              onClick={() => props.onChange(tab.id)}
              class={cn(
                'shrink-0 whitespace-nowrap rounded-md px-2.5 py-1 text-xs font-medium transition-colors outline-none focus-visible:ring-2 focus-visible:ring-accent',
                isActive()
                  ? 'bg-active text-ink shadow-xs'
                  : 'text-ink-muted hover:bg-hover hover:text-ink'
              )}
            >
              {tab.label}
            </button>
          );
        }}
      </For>
    </div>
  );
}

export interface CalendarModePanelProps {
  mode: Exclude<CalendarMode, 'calendar'>;
  onBackToCalendar: () => void;
  showSchedulingActions?: boolean;
}

/**
 * Secondary panel rendered when the user switches to Переговорки or Слоты записи.
 */
export function CalendarModePanel(props: CalendarModePanelProps) {
  const splitRouter = useOptionalSplitRouter();
  let navigate: ReturnType<typeof useNavigate> | undefined;
  try {
    navigate = useNavigate();
  } catch {
    navigate = undefined;
  }
  const openScheduling = () => {
    if (splitRouter) {
      fireAndForget(splitRouter.navigate('/scheduling'), 'calendar-mode-panel');
      return;
    }
    if (navigate) {
      navigate('/app/scheduling');
      return;
    }
    window.location.assign('/app/scheduling');
  };
  return (
    <section
      data-testid={`calendar-mode-panel-${props.mode}`}
      class="flex size-full min-h-0 min-w-0 flex-1 items-center justify-center overflow-y-auto p-6"
    >
      <Switch>
        <Match when={props.mode === 'rooms'}>
          <div class="flex w-full max-w-md flex-col items-center gap-3 rounded-xl border border-edge bg-surface p-6 text-center shadow-xs">
            <h2 class="text-sm font-semibold text-ink">Переговорки</h2>
            <p class="text-xs text-ink-muted">
              Нет подключённых переговорных комнат. Добавьте ресурсы календаря,
              чтобы бронировать переговорки напрямую из расписания.
            </p>
            <Button
              variant="secondary"
              size="sm"
              onClick={props.onBackToCalendar}
            >
              Вернуться к календарю
            </Button>
          </div>
        </Match>
        <Match when={props.mode === 'slots'}>
          <div class="flex w-full max-w-md flex-col items-center gap-3 rounded-xl border border-edge bg-surface p-6 text-center shadow-xs">
            <h2 class="text-sm font-semibold text-ink">Слоты записи</h2>
            <p class="text-xs text-ink-muted">
              Управляйте ссылками для бронирования и доступными временными
              слотами для встреч.
            </p>
            <div class="flex flex-wrap items-center justify-center gap-2">
              <Show when={props.showSchedulingActions !== false}>
                <Button variant="primary" size="sm" onClick={openScheduling}>
                  Открыть расписание и ссылки
                </Button>
              </Show>
              <Button
                variant="secondary"
                size="sm"
                onClick={props.onBackToCalendar}
              >
                Вернуться к календарю
              </Button>
            </div>
          </div>
        </Match>
      </Switch>
    </section>
  );
}
