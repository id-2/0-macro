/**
 * @vitest-environment jsdom
 */
import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import { QueryClient, QueryClientProvider } from '@tanstack/solid-query';
import { createRoot, createSignal } from 'solid-js';
import {
  afterAll,
  afterEach,
  beforeAll,
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from 'vitest';

beforeAll(() => {
  setInterfaceLanguage('en');
});
afterAll(() => {
  setInterfaceLanguage(DEFAULT_LANGUAGE);
});

import type { CalendarAccount } from '../hooks/use-calendar-accounts';
import type { CalendarSettingsMenuControls } from './CalendarSettingsDropdown';
import type { TurnOffCalendarTarget } from './TurnOffCalendarDialog';

let coarsePointer = false;

function installMatchMedia() {
  Object.defineProperty(window, 'matchMedia', {
    writable: true,
    configurable: true,
    value: (query: string): MediaQueryList => ({
      get matches() {
        return query === '(pointer: coarse)' ? coarsePointer : false;
      },
      media: query,
      onchange: null,
      addListener: () => {},
      removeListener: () => {},
      addEventListener: () => {},
      removeEventListener: () => {},
      dispatchEvent: () => false,
    }),
  });
}

installMatchMedia();

// Import after matchMedia is installed so isTouchDevice subscribes to it.
const { UserContextProvider } = await import('@core/context/user');
const { CalendarSettingsDropdown } = await import('./CalendarSettingsDropdown');
const { TurnOffCalendarDialog } = await import('./TurnOffCalendarDialog');
const { useCalendarPreferences } = await import('../utils/preferences');

function setPhoneMode(phone: boolean) {
  coarsePointer = phone;
  if (phone) {
    document.documentElement.dataset.nativeHorizontalSizeClass = 'compact';
  } else {
    delete document.documentElement.dataset.nativeHorizontalSizeClass;
  }
  window.dispatchEvent(new Event('resize'));
}

const CONNECTED_ACCOUNT: CalendarAccount = {
  linkId: 'link-1',
  emailAddress: 'alex@example.com',
  provider: 'GMAIL',
  action: 'turnOff',
  consentScopes: 'gmail_and_calendar',
  stoppedSyncing: false,
};

function renderSettingsMenu(
  overrides?: Partial<CalendarSettingsMenuControls>
) {
  const [turnOffTarget, setTurnOffTarget] =
    createSignal<TurnOffCalendarTarget | null>(null);
  const controls: CalendarSettingsMenuControls = {
    calendarView: {
      displaySettings: {
        showWeekends: true,
        highlightWeekends: true,
        showWorkingHours: true,
        workingHoursStart: '09:00',
        workingHoursEnd: '18:00',
        weekStartsOn: 0,
        timeFormat: '12-hour',
      },
    },
    weekStartLabel: () => 'Sunday',
    timeFormatLabel: () => '12-hour',
    changeShowWeekends: vi.fn(),
    changeHighlightWeekends: vi.fn(),
    changeShowWorkingHours: vi.fn(),
    changeWorkingHoursStart: vi.fn(),
    changeWorkingHoursEnd: vi.fn(),
    changeWeekStartsOn: vi.fn(),
    changeTimeFormat: vi.fn(),
    printSchedule: vi.fn(),
    accounts: () => [CONNECTED_ACCOUNT],
    runAccountAction: (account) => {
      if (account.action === 'turnOff') {
        setTurnOffTarget({
          linkId: account.linkId,
          emailAddress: account.emailAddress,
        });
      }
    },
    connectAnotherAccount: vi.fn(),
    turnOffTarget,
    clearTurnOffTarget: () => setTurnOffTarget(null),
    ...overrides,
  };

  const queryClient = new QueryClient();
  render(() => (
    <QueryClientProvider client={queryClient}>
      <UserContextProvider>
        <button type="button">Create</button>
        <CalendarSettingsDropdown controls={controls} sidebar />
      </UserContextProvider>
    </QueryClientProvider>
  ));

  return {
    controls,
    trigger: () => screen.getByRole('button', { name: 'Calendar settings' }),
  };
}

function nextFrame() {
  return new Promise<void>((resolve) =>
    requestAnimationFrame(() => requestAnimationFrame(() => resolve()))
  );
}

async function openTurnOffFromMenu(trigger: HTMLElement) {
  trigger.focus();
  fireEvent.keyDown(trigger, { key: 'Enter' });
  const item = await screen.findByRole('menuitem', {
    name: /alex@example\.com/,
  });
  item.focus();
  expect(document.activeElement).toBe(item);
  fireEvent.keyDown(item, { key: 'Enter' });
  await waitFor(() => expect(item.isConnected).toBe(false));
  // Let the unmounted menu's queued close-focus cleanup finish while the
  // dialog is open, as happens before a user dismisses the confirmation.
  await nextFrame();
  return await screen.findByRole('dialog', { name: 'Turn off calendar' });
}

const nativeGetComputedStyle = window.getComputedStyle.bind(window);

class StubResizeObserver implements ResizeObserver {
  observe() {}
  unobserve() {}
  disconnect() {}
}

beforeEach(() => {
  vi.stubGlobal('scrollTo', () => {});
  vi.stubGlobal('ResizeObserver', StubResizeObserver);
  // Real browsers report "none" / "0s" when an element has no CSS animation
  // or transition; jsdom returns "", which makes solid-presence and Corvu
  // Drawer wait forever for animationend / transitionend.
  vi.spyOn(window, 'getComputedStyle').mockImplementation((element, pseudo) => {
    const styles = nativeGetComputedStyle(element, pseudo);
    return new Proxy(styles, {
      get(target, prop, receiver) {
        if (prop === 'animationName') {
          return target.animationName || 'none';
        }
        if (prop === 'transitionDuration') {
          return target.transitionDuration || '0s';
        }
        const value = Reflect.get(target, prop, receiver);
        return typeof value === 'function' ? value.bind(target) : value;
      },
    });
  });
});

afterEach(() => {
  cleanup();
  setPhoneMode(false);
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe('CalendarSettingsDropdown turn-off confirmation focus', () => {
  it('returns focus to the Calendar settings button on desktop after Escape, Cancel, and outside click', async () => {
    setPhoneMode(false);
    const { trigger } = renderSettingsMenu();

    // Escape
    const dialogAfterEscape = await openTurnOffFromMenu(trigger());
    expect(dialogAfterEscape.hasAttribute('data-corvu-drawer-content')).toBe(
      false
    );
    const cancelOnEscape = screen.getByRole('button', { name: 'Cancel' });
    await waitFor(() => expect(document.activeElement).toBe(cancelOnEscape));
    fireEvent.keyDown(dialogAfterEscape, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(trigger()));

    // Cancel click
    await openTurnOffFromMenu(trigger());
    const cancelButton = screen.getByRole('button', { name: 'Cancel' });
    await waitFor(() => expect(document.activeElement).toBe(cancelButton));
    fireEvent.click(cancelButton);
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(trigger()));

    // Click outside on the modal scrim
    const dialogOnOutsideClick = await openTurnOffFromMenu(trigger());
    await waitFor(() =>
      expect(document.activeElement).toBe(
        screen.getByRole('button', { name: 'Cancel' })
      )
    );
    const overlay = dialogOnOutsideClick.parentElement?.previousElementSibling;
    expect(overlay).toBeTruthy();
    fireEvent.pointerDown(overlay as Element);
    fireEvent.mouseDown(overlay as Element);
    fireEvent.click(overlay as Element);
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(trigger()));
  });

  it('returns focus to the Calendar settings button on phone after Escape, Cancel, and outside tap', async () => {
    setPhoneMode(true);
    const { trigger } = renderSettingsMenu();

    // Cancel click on the phone drawer
    const dialogOnCancel = await openTurnOffFromMenu(trigger());
    expect(dialogOnCancel.hasAttribute('data-corvu-drawer-content')).toBe(true);
    await waitFor(() =>
      expect(dialogOnCancel.contains(document.activeElement)).toBe(true)
    );
    const cancelButton = screen.getByRole('button', { name: 'Cancel' });
    fireEvent.click(cancelButton);
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(trigger()));

    // Escape on the phone drawer
    const dialogOnEscape = await openTurnOffFromMenu(trigger());
    fireEvent.keyDown(dialogOnEscape, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(trigger()));

    // Outside tap on the phone drawer overlay
    await openTurnOffFromMenu(trigger());
    const overlay = document.querySelector('[data-corvu-drawer-overlay]');
    expect(overlay).toBeTruthy();
    fireEvent.pointerDown(overlay as Element);
    fireEvent.pointerUp(overlay as Element);
    fireEvent.click(overlay as Element);
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(trigger()));
  });

  it('keeps returning focus to the opener button when no returnFocus is passed', async () => {
    setPhoneMode(false);
    const [target, setTarget] = createSignal<TurnOffCalendarTarget | null>(
      null
    );
    const queryClient = new QueryClient();
    render(() => (
      <QueryClientProvider client={queryClient}>
        <UserContextProvider>
          <button
            type="button"
            onClick={() =>
              setTarget({
                linkId: CONNECTED_ACCOUNT.linkId,
                emailAddress: CONNECTED_ACCOUNT.emailAddress,
              })
            }
          >
            Disconnect
          </button>
          <TurnOffCalendarDialog
            target={target()}
            onClose={() => setTarget(null)}
          />
        </UserContextProvider>
      </QueryClientProvider>
    ));

    const disconnect = screen.getByRole('button', { name: 'Disconnect' });
    disconnect.focus();
    fireEvent.click(disconnect);
    const cancelButton = await screen.findByRole('button', { name: 'Cancel' });
    await waitFor(() => expect(document.activeElement).toBe(cancelButton));
    fireEvent.click(cancelButton);
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(disconnect));
  });
});

describe('CalendarSettingsDropdown display and print controls', () => {
  it('defaults calendar preferences to Monday week start, weekend tinting, and 09:00-18:00 working hours', () => {
    localStorage.clear();
    createRoot((dispose) => {
      const [preferences] = useCalendarPreferences();
      expect(preferences.weekStartsOn).toBe(1);
      expect(preferences.highlightWeekends).toBe(true);
      expect(preferences.showWorkingHours).toBe(true);
      expect(preferences.workingHoursStart).toBe('09:00');
      expect(preferences.workingHoursEnd).toBe('18:00');
      expect(preferences.workingDays).toEqual([1, 2, 3, 4, 5]);
      dispose();
    });
  });

  it('toggles weekend highlighting, working hours, and invokes Print / PDF', async () => {
    setPhoneMode(false);
    const { trigger, controls } = renderSettingsMenu();
    const button = trigger();
    button.focus();
    fireEvent.keyDown(button, { key: 'Enter' });

    const highlightToggle = await screen.findByRole('menuitemcheckbox', {
      name: 'Highlight weekends',
    });
    const workingHoursToggle = await screen.findByRole('menuitemcheckbox', {
      name: 'Show working hours',
    });
    expect(highlightToggle.getAttribute('aria-checked')).toBe('true');
    expect(workingHoursToggle.getAttribute('aria-checked')).toBe('true');

    highlightToggle.focus();
    fireEvent.keyDown(highlightToggle, { key: 'Enter' });
    expect(controls.changeHighlightWeekends).toHaveBeenCalledWith(false);

    workingHoursToggle.focus();
    fireEvent.keyDown(workingHoursToggle, { key: 'Enter' });
    expect(controls.changeShowWorkingHours).toHaveBeenCalledWith(false);

    const printItem = await screen.findByRole('menuitem', {
      name: 'Print / PDF',
    });
    printItem.focus();
    fireEvent.keyDown(printItem, { key: 'Enter' });
    expect(controls.printSchedule).toHaveBeenCalledTimes(1);
  });
});
