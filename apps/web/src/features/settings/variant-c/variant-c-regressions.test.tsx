import type { SettingsTab } from '@core/constant/SettingsState';
import type { SettingsTabGroup } from '@core/constant/settingsTabsConfig';
import { BLOCKABLE_NOTIFICATION_EVENT_TYPES } from '@notifications/notification-event-catalog';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import { createSignal, type JSX, type ParentProps } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { SettingsSearchResult } from '../core/settings-search';
import { MobileSettingsSheet } from '../MobileSettingsSheet';
import { NotificationsHubView } from './hubs/NotificationsHubView';
import { SettingsSidebarV2 } from './SettingsSidebarV2';

const mocks = vi.hoisted(() => ({
  batchMutateAsync: vi.fn(),
  disabledTypes: [] as string[],
}));

vi.mock('@core/mobile/virtualKeyboard', () => ({
  virtualKeyboardVisible: () => false,
}));
vi.mock('@queries/notification/type-preferences', () => ({
  useNotificationTypePreferencesQuery: () => ({
    isError: false,
    isSuccess: true,
    isPending: false,
    get data() {
      return { disabled_types: mocks.disabledTypes };
    },
  }),
  useBatchSetNotificationTypesMutation: () => ({
    mutateAsync: mocks.batchMutateAsync,
    isPending: false,
  }),
  useSetNotificationTypeEnabledMutation: () => ({
    mutateAsync: vi.fn(),
    isPending: false,
  }),
}));
vi.mock('@app/lib/analytics/posthog', () => ({
  useFeatureFlag: () => () => ({ enabled: true, ready: true }),
}));
vi.mock('@queries/computers/computers', () => ({
  useRoxComputersRollout: () => () => ({ enabled: true, ready: true }),
}));
vi.mock('../Notifications', () => ({
  Notifications: (props: { section?: string }) => (
    <div data-testid="notifications-section">{props.section}</div>
  ),
}));
vi.mock('../components/machines-request-badge', () => ({
  MachinesRequestBadge: () => null,
}));
vi.mock('@core/component/Toast/Toast', () => ({
  toast: { failure: vi.fn(), success: vi.fn() },
}));
vi.mock('@ui', () => ({
  cn: (...values: unknown[]) => values.filter(Boolean).join(' '),
  Layer: (props: ParentProps) => props.children,
  Surface: (props: ParentProps) => <div>{props.children}</div>,
  Button: (props: JSX.ButtonHTMLAttributes<HTMLButtonElement>) => (
    <button {...props} />
  ),
  pressHandlers: (fn: () => void) => ({ onClick: fn }),
}));

class ResizeObserverStub {
  observe() {}
  unobserve() {}
  disconnect() {}
}

beforeEach(() => {
  vi.stubGlobal('ResizeObserver', ResizeObserverStub);
  vi.stubGlobal('scrollTo', vi.fn());
  mocks.batchMutateAsync.mockReset().mockResolvedValue(undefined);
  mocks.disabledTypes = [];
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const dummyIcon = () => <svg />;

const sampleResult: SettingsSearchResult = {
  id: 'Email:Email signatures',
  tab: 'Email',
  title: 'Email signatures',
  target: 'signatures',
  keywords: 'signature',
  group: 'Communications',
  page: {
    tab: 'Email',
    label: 'Email',
    englishLabel: 'Email',
    icon: dummyIcon,
    keywords: ['email'],
  },
};

describe('Variant C regressions', () => {
  it('calls onSelectHub before onSelectResult so search selection is preserved', () => {
    const order: string[] = [];
    render(() => (
      <SettingsSidebarV2
        activeHub="account"
        results={[sampleResult]}
        searchable={false}
        searchQuery="signature"
        onSearchQueryChange={() => {}}
        onSelectHub={(hub, tab, subTab) =>
          order.push(`hub:${hub}:${tab}:${subTab}`)
        }
        onSelectResult={(result) => order.push(`result:${result.id}`)}
        showAdmin={false}
        showApps={false}
      />
    ));

    fireEvent.click(screen.getByText('Email signatures'));
    expect(order).toEqual([
      'hub:communications:Email:mail',
      'result:Email:Email signatures',
    ]);
    expect(document.querySelector('[data-settings-footer="apps"]')).toBeNull();
  });

  it('supports Variant C props on MobileSettingsSheet', () => {
    const groups: SettingsTabGroup[] = [
      {
        id: 'settings',
        label: 'Settings',
        items: [
          {
            tab: 'Account',
            label: 'Account & Access',
            englishLabel: 'Account & Access',
            icon: dummyIcon,
            keywords: [],
          },
        ],
      },
    ];
    const onSelectSearchResult = vi.fn();
    render(() => (
      <MobileSettingsSheet
        open
        page={'Subscription' as SettingsTab}
        groups={groups}
        action={<div data-testid="team-action" />}
        isPageAvailable={() => true}
        resolvePageLabel={() => 'Billing Hub'}
        onSelectSearchResult={onSelectSearchResult}
        name="Alex"
        email="alex@example.com"
        avatar={<span>A</span>}
        onClose={() => {}}
        onNavigate={() => {}}
        onLogout={() => {}}
        renderPage={(page) => <div data-testid="rendered-page">{page}</div>}
      />
    ));

    expect(screen.getByTestId('rendered-page').textContent).toBe(
      'Subscription'
    );
    expect(screen.getByRole('heading', { name: 'Billing Hub' })).toBeTruthy();
  });

  it('detects active notification preset and sends a single batched diff', () => {
    render(() => (
      <NotificationsHubView subTab="matrix" onSubTabChange={() => {}} />
    ));

    const important = document.querySelector(
      '[data-notification-preset="important"]'
    );
    const focus = document.querySelector('[data-notification-preset="focus"]');
    expect(important?.getAttribute('aria-pressed')).toBe('true');
    expect(focus?.getAttribute('aria-pressed')).toBe('false');
    expect(screen.getByTestId('notifications-section').textContent).toBe(
      'matrix'
    );

    fireEvent.click(focus as HTMLButtonElement);
    expect(mocks.batchMutateAsync).toHaveBeenCalledTimes(1);
    const changes = mocks.batchMutateAsync.mock.calls[0][0] as {
      type: string;
      enabled: boolean;
    }[];
    expect(changes.length).toBe(BLOCKABLE_NOTIFICATION_EVENT_TYPES.length - 2);
    expect(changes.every((c) => c.enabled === false)).toBe(true);
    expect(changes.some((c) => c.type === 'calendar_event_reminder')).toBe(
      false
    );
  });

  it('says what a preset covers and undoes exactly what it changed', async () => {
    const [disabled, setDisabled] = createSignal<string[]>(['new_email']);
    Object.defineProperty(mocks, 'disabledTypes', {
      configurable: true,
      get: disabled,
      set: setDisabled,
    });
    mocks.batchMutateAsync.mockImplementation(
      async (changes: { type: string; enabled: boolean }[]) => {
        const next = new Set(disabled());
        for (const change of changes) {
          if (change.enabled) next.delete(change.type);
          else next.add(change.type);
        }
        setDisabled([...next]);
      }
    );
    render(() => (
      <NotificationsHubView subTab="matrix" onSubTabChange={() => {}} />
    ));
    expect(
      document.querySelector('[data-notification-preset="custom"]')
    ).toBeTruthy();

    fireEvent.click(
      document.querySelector(
        '[data-notification-preset="important"]'
      ) as HTMLButtonElement
    );
    const undo = await screen.findByRole('button', { name: 'Отменить' });
    expect(disabled()).toEqual([]);

    fireEvent.click(undo);
    await waitFor(() => expect(disabled()).toEqual(['new_email']));
    expect(screen.queryByRole('button', { name: 'Отменить' })).toBeNull();
  });
});
