import { t } from '@app/lib/i18n';
import { useOptionalSplitRouter } from '@app/lib/split-router';
import { toast } from '@core/component/Toast/Toast';
import { writeClipboardData } from '@core/util/dataTransfer';
import { fireAndForget } from '@core/util/fireAndForget';
import { useNavigate } from '@solidjs/router';
import { Button, cn } from '@ui';
import { For, type JSX, Match, Show, Switch } from 'solid-js';
import { match } from 'ts-pattern';

export type CalendarMode = 'calendar' | 'rooms' | 'slots';

const CALENDAR_MODES: readonly CalendarMode[] = ['calendar', 'rooms', 'slots'];

function calendarModeLabel(mode: CalendarMode): string {
  return match(mode)
    .with('calendar', () => t('calendarExtra.modeCalendar'))
    .with('rooms', () => t('calendarExtra.modeRooms'))
    .with('slots', () => t('calendarExtra.modeSlots'))
    .exhaustive();
}

/** The mode an arrow, Home or End key moves to from `mode`. */
function modeForKey(key: string, mode: CalendarMode): CalendarMode | undefined {
  const index = CALENDAR_MODES.indexOf(mode);
  const last = CALENDAR_MODES.length - 1;
  switch (key) {
    case 'ArrowRight':
      return CALENDAR_MODES[index === last ? 0 : index + 1];
    case 'ArrowLeft':
      return CALENDAR_MODES[index === 0 ? last : index - 1];
    case 'Home':
      return CALENDAR_MODES[0];
    case 'End':
      return CALENDAR_MODES[last];
    default:
      return undefined;
  }
}

export interface CalendarModeTabsProps {
  activeMode: CalendarMode;
  onChange: (mode: CalendarMode) => void;
  class?: string;
}

/**
 * Compact header tabs for switching between Calendar, Meeting Rooms, and
 * Booking Slots. One tab stop; arrow keys, Home and End move between tabs.
 */
export function CalendarModeTabs(props: CalendarModeTabsProps) {
  const tabs = new Map<CalendarMode, HTMLButtonElement>();
  const moveByKey = (event: KeyboardEvent, mode: CalendarMode) => {
    const next = modeForKey(event.key, mode);
    if (next === undefined) return;
    event.preventDefault();
    event.stopPropagation();
    tabs.get(next)?.focus();
    props.onChange(next);
  };
  return (
    <div
      role="tablist"
      aria-label={t('calendarExtra.modesLabel')}
      data-testid="calendar-mode-tabs"
      class={cn(
        'flex h-8 max-w-full shrink-0 items-stretch gap-0.5 overflow-x-auto rounded-lg border border-edge bg-surface p-0.5 touch:h-11',
        props.class
      )}
    >
      <For each={CALENDAR_MODES}>
        {(mode) => {
          const isActive = () => props.activeMode === mode;
          return (
            <button
              ref={(element) => tabs.set(mode, element)}
              type="button"
              role="tab"
              aria-selected={isActive()}
              tabIndex={isActive() ? 0 : -1}
              data-testid={`calendar-mode-tab-${mode}`}
              onClick={() => props.onChange(mode)}
              onKeyDown={(event) => moveByKey(event, mode)}
              class={cn(
                'relative shrink-0 whitespace-nowrap rounded-md px-3 text-xs outline-none transition-colors focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-edge-focus',
                isActive()
                  ? 'bg-active font-semibold text-ink after:absolute after:inset-x-3 after:bottom-0.5 after:h-0.5 after:rounded-full after:bg-accent after:content-[""]'
                  : 'font-medium text-ink-muted hover:bg-hover hover:text-ink'
              )}
            >
              {calendarModeLabel(mode)}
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

/** Opens an app page in this split, or in the window outside of one. */
function useOpenPage() {
  const splitRouter = useOptionalSplitRouter();
  let navigate: ReturnType<typeof useNavigate> | undefined;
  try {
    navigate = useNavigate();
  } catch {
    navigate = undefined;
  }
  return (path: '/scheduling' | '/calendar/settings') => {
    if (splitRouter) {
      fireAndForget(splitRouter.navigate(path), 'calendar-mode-panel');
      return;
    }
    if (navigate) {
      navigate(`/app${path}`);
      return;
    }
    window.location.assign(`/app${path}`);
  };
}

async function copyRoomsRequest() {
  const copied = await writeClipboardData({
    'text/plain': t('calendarExtra.roomsRequest'),
  });
  if (copied) toast.success(t('calendarExtra.roomsRequestCopied'));
  else toast.failure(t('calendarExtra.roomsRequestFailed'));
}

function ModeCard(props: { title: string; children: JSX.Element }) {
  return (
    <div class="flex w-full max-w-md flex-col items-center gap-3 rounded-xl border border-edge bg-surface p-6 text-center shadow-xs">
      <h2 class="text-sm font-semibold text-ink">{props.title}</h2>
      {props.children}
    </div>
  );
}

/** Secondary panel rendered when the user switches to rooms or booking slots. */
export function CalendarModePanel(props: CalendarModePanelProps) {
  const openPage = useOpenPage();
  const backButton = () => (
    <Button variant="secondary" size="sm" onClick={props.onBackToCalendar}>
      {t('calendarExtra.backToCalendar')}
    </Button>
  );
  return (
    <section
      data-testid={`calendar-mode-panel-${props.mode}`}
      aria-label={calendarModeLabel(props.mode)}
      class="flex size-full min-h-0 min-w-0 flex-1 items-center justify-center overflow-y-auto p-6"
    >
      <Switch>
        <Match when={props.mode === 'rooms'}>
          <ModeCard title={calendarModeLabel('rooms')}>
            <p class="text-sm text-ink">{t('calendarExtra.roomsNone')}</p>
            <p class="text-xs text-ink-muted">{t('calendarExtra.roomsHow')}</p>
            <p class="text-xs text-ink-muted">
              {t('calendarExtra.roomsRights')}
            </p>
            <div class="flex flex-wrap items-center justify-center gap-2">
              <Button
                variant="primary"
                size="sm"
                onClick={() => openPage('/calendar/settings')}
              >
                {t('calendarExtra.roomsOpenSettings')}
              </Button>
              <Button
                variant="secondary"
                size="sm"
                onClick={() =>
                  fireAndForget(copyRoomsRequest(), 'calendar-rooms-request')
                }
              >
                {t('calendarExtra.roomsCopyRequest')}
              </Button>
              {backButton()}
            </div>
          </ModeCard>
        </Match>
        <Match when={props.mode === 'slots'}>
          <ModeCard title={calendarModeLabel('slots')}>
            <p class="text-xs text-ink-muted">{t('calendarExtra.slotsText')}</p>
            <div class="flex flex-wrap items-center justify-center gap-2">
              <Show when={props.showSchedulingActions !== false}>
                <Button
                  variant="primary"
                  size="sm"
                  onClick={() => openPage('/scheduling')}
                >
                  {t('calendarExtra.slotsOpen')}
                </Button>
              </Show>
              {backButton()}
            </div>
          </ModeCard>
        </Match>
      </Switch>
    </section>
  );
}
