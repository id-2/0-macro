import type { Host } from '@rox-one/extension-sdk';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { For, type JSX, Show } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  collectDueIds,
  parseAndValidateSchedule,
  scheduleMessage,
} from './model';
import { ScheduledQueuePanel, ScheduleSendMenuSlot } from './views';

function makeTestKit(): ExtensionUiKit {
  const box = (props: {
    children?: JSX.Element;
    class?: string;
    role?: string;
    'data-testid'?: string;
  }) => (
    <div
      class={props.class}
      role={props.role as JSX.AriaAttributes['role']}
      data-testid={props['data-testid']}
    >
      {props.children}
    </div>
  );
  const Panel = Object.assign(box, { Header: box, Body: box });
  const Card = Object.assign(box, { Header: box, Title: box, Body: box });
  const Select = Object.assign(
    (props: {
      options?: Array<{ value: string; label: string }>;
      'aria-label'?: string;
      onChange?: (opt: { value: string; label: string } | null) => void;
    }) => (
      <select
        aria-label={props['aria-label']}
        onChange={(event) => {
          const opt =
            props.options?.find(
              (item) => item.value === event.currentTarget.value
            ) ?? null;
          props.onChange?.(opt);
        }}
      >
        <For each={props.options}>
          {(opt) => <option value={opt.value}>{opt.label}</option>}
        </For>
      </select>
    ),
    { Trigger: box, Value: box, Icon: box, Content: box, Listbox: box }
  );
  return {
    Card,
    Panel,
    Surface: box,
    Button: (props: {
      children?: JSX.Element;
      disabled?: boolean;
      onClick?: () => void;
      'data-testid'?: string;
    }) => (
      <button
        type="button"
        disabled={props.disabled}
        data-testid={props['data-testid']}
        onClick={() => props.onClick?.()}
      >
        {props.children}
      </button>
    ),
    ButtonGroup: box,
    Input: (props: {
      value?: string;
      placeholder?: string;
      'aria-label'?: string;
      onInput?: (
        event: InputEvent & { currentTarget: HTMLInputElement }
      ) => void;
    }) => (
      <input
        value={props.value ?? ''}
        placeholder={props.placeholder}
        aria-label={props['aria-label']}
        onInput={(event) => props.onInput?.(event)}
      />
    ),
    InputGroup: box,
    TextField: box,
    Select,
    Checkbox: box,
    ToggleSwitch: box,
    Slider: box,
    Tabs: box,
    TabSelector: box,
    Dialog: box,
    ConfirmDialog: (props: {
      open?: boolean;
      title?: string;
      confirmLabel?: string;
      onConfirm?: () => void;
    }) => (
      <Show when={props.open}>
        <div role="dialog">
          <span>{props.title}</span>
          <button type="button" onClick={() => props.onConfirm?.()}>
            {props.confirmLabel}
          </button>
        </div>
      </Show>
    ),
    Dropdown: box,
    Tooltip: box,
    HoverCard: box,
    Badge: (props: { children?: JSX.Element }) => <span>{props.children}</span>,
    CountBadge: (props: { count?: number }) => <span>{props.count}</span>,
    ProgressRing: box,
    ProgressPill: box,
    Spinner: box,
    Skeleton: {},
    EmptyStatePanel: (props: { title?: string; children?: JSX.Element }) => (
      <div>
        <span>{props.title}</span>
        {props.children}
      </div>
    ),
    FileTree: {},
    ColorPicker: {},
    DatePicker: (props: {
      value?: string;
      'aria-label'?: string;
      onChange?: (val: string) => void;
    }) => (
      <input
        type="date"
        aria-label={props['aria-label']}
        value={props.value ?? ''}
        onInput={(event) => props.onChange?.(event.currentTarget.value)}
      />
    ),
    CommandMenuShell: box,
    ViewShell: box,
    SplitPanel: box,
    DiffView: {},
    QueryChart: box,
    Kanban: box,
    Gantt: {},
    CodeMirror: box,
    LexicalMarkdown: box,
    toast: {
      success: vi.fn(),
      failure: vi.fn(),
      alert: vi.fn(),
      loading: vi.fn(),
      promise: (v: unknown) => v,
      embed: vi.fn(),
      custom: vi.fn(),
      dismiss: vi.fn(),
      isNewest: () => false,
    },
  };
}

function makeFakeHost(): Host {
  const store = new Map<string, { value: unknown; revision: number }>();
  const controller = new AbortController();
  return {
    context: {
      packageId: 'rox.scheduled-send',
      version: '0.1.0',
      profileId: 'p1',
      installId: 'i1',
      locale: 'en',
      signal: controller.signal,
    },
    settings: {
      get: () => undefined as never,
      set: async () => {},
      onChange: () => () => {},
    },
    storage: {
      get: async <T,>(key: string) =>
        store.get(key) as { value: T; revision: number } | undefined,
      set: async (key: string, value: unknown) => {
        const revision = (store.get(key)?.revision ?? 0) + 1;
        store.set(key, { value, revision });
        return { revision };
      },
      delete: async (key: string) => {
        store.delete(key);
      },
      list: async () => Array.from(store.keys()),
    },
    permissions: {
      has: () => true,
      onChange: () => () => {},
    },
    log: { info: vi.fn(), warn: vi.fn(), error: vi.fn() },
    ui: {
      open: vi.fn(async () => {}),
      toast: vi.fn(),
      t: (key: string, values?: Record<string, string | number>) =>
        values ? `${key}:${JSON.stringify(values)}` : key,
      openBeside: vi.fn(async () => {}),
    },
  } as unknown as Host;
}

beforeEach(() => {
  registerExtensionUiKit(makeTestKit());
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
});

describe('rox.scheduled-send model and views', () => {
  it('rejects past timestamps and invalid dates', () => {
    const now = Date.UTC(2026, 11, 21, 12, 0, 0);
    expect(parseAndValidateSchedule('2026-12-20', '12:00', 'utc', now)).toEqual(
      {
        ok: false,
        reasonKey: 'error_past_timestamp',
      }
    );
    expect(parseAndValidateSchedule('2026-02-30', '12:00', 'utc', now)).toEqual(
      {
        ok: false,
        reasonKey: 'error_invalid_date',
      }
    );
    const ok = parseAndValidateSchedule('2026-12-22', '09:30', 'utc', now);
    expect(ok.ok).toBe(true);
  });

  it('collects only due pending entries', () => {
    const now = Date.UTC(2026, 11, 21, 12, 0, 0);
    const created = scheduleMessage(
      [],
      {
        conversationId: 'c1',
        body: 'Status ping',
        datePart: '2026-12-22',
        timePart: '09:00',
        timezoneMode: 'utc',
      },
      now
    );
    expect(created.ok).toBe(true);
    if (!created.ok) return;
    expect(collectDueIds(created.queue, now + 1000)).toEqual([]);
    expect(collectDueIds(created.queue, created.item.scheduledForMs)).toEqual([
      created.item.id,
    ]);
  });

  it('opens queue panel from send menu slot and confirms cancel', async () => {
    const host = makeFakeHost();
    render(() => (
      <div>
        <ScheduleSendMenuSlot
          host={host}
          slot="composer-send-menu"
          props={{ conversation: 'agent', sessionId: 's1' }}
        />
        <ScheduledQueuePanel host={host} />
      </div>
    ));

    fireEvent.click(screen.getByTestId('schedule-send-menu-item'));
    expect(host.ui.open).toHaveBeenCalledWith('queue-panel');

    fireEvent.input(screen.getByLabelText('aria_message_body'), {
      target: { value: 'Follow up tomorrow' },
    });
    fireEvent.input(screen.getByLabelText('aria_date_picker'), {
      target: { value: '2027-01-15' },
    });
    fireEvent.click(screen.getByText('action_schedule'));
    await screen.findByText('Follow up tomorrow');

    fireEvent.click(screen.getByText('action_cancel'));
    fireEvent.click(screen.getByText('action_confirm_cancel'));
    await screen.findByText('status_cancelled');
  });
});
