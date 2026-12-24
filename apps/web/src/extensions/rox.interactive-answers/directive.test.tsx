import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { For, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  InteractiveChoiceWidget,
  InteractiveFormWidget,
  MessageDirectiveView,
} from './directive';

function makeTestKit(): ExtensionUiKit {
  const passThrough = (props: {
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
  return {
    Card: passThrough,
    Panel: passThrough,
    Surface: passThrough,
    Button: (props: {
      children?: JSX.Element;
      disabled?: boolean;
      onClick?: () => void;
    }) => (
      <button
        type="button"
        disabled={props.disabled}
        onClick={() => props.onClick?.()}
      >
        {props.children}
      </button>
    ),
    ButtonGroup: passThrough,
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
    InputGroup: passThrough,
    TextField: passThrough,
    Select: (props: {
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
    Checkbox: (props: {
      children?: JSX.Element;
      checked?: boolean;
      disabled?: boolean;
      onChange?: (checked: boolean) => void;
    }) => (
      <label>
        <input
          type="checkbox"
          checked={props.checked}
          disabled={props.disabled}
          onChange={(event) => props.onChange?.(event.currentTarget.checked)}
        />
        <span>{props.children}</span>
      </label>
    ),
    ToggleSwitch: (props: {
      label?: string;
      checked?: boolean;
      onChange?: (checked: boolean) => void;
    }) => (
      <label>
        <input
          type="checkbox"
          checked={props.checked}
          onChange={(event) => props.onChange?.(event.currentTarget.checked)}
        />
        <span>{props.label}</span>
      </label>
    ),
    Slider: (props: {
      'aria-label'?: string;
      value?: number[];
      minValue?: number;
      maxValue?: number;
      onChange?: (values: number[]) => void;
    }) => (
      <input
        type="range"
        aria-label={props['aria-label']}
        min={props.minValue}
        max={props.maxValue}
        value={props.value?.[0] ?? 1}
        onInput={(event) =>
          props.onChange?.([Number(event.currentTarget.value)])
        }
      />
    ),
    Tabs: passThrough,
    TabSelector: passThrough,
    Dialog: passThrough,
    ConfirmDialog: passThrough,
    Dropdown: passThrough,
    Tooltip: passThrough,
    HoverCard: passThrough,
    Badge: (props: { children?: JSX.Element }) => <span>{props.children}</span>,
    CountBadge: passThrough,
    ProgressRing: (props: { fraction?: number }) => (
      <span data-testid="progress-ring">{props.fraction}</span>
    ),
    ProgressPill: (props: { label?: string }) => (
      <span data-testid="progress-pill">{props.label}</span>
    ),
    Spinner: passThrough,
    Skeleton: {},
    EmptyStatePanel: passThrough,
    FileTree: {},
    ColorPicker: {},
    DatePicker: passThrough,
    CommandMenuShell: passThrough,
    ViewShell: passThrough,
    SplitPanel: passThrough,
    DiffView: {},
    QueryChart: passThrough,
    Kanban: passThrough,
    Gantt: {},
    CodeMirror: passThrough,
    LexicalMarkdown: passThrough,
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

beforeEach(() => {
  registerExtensionUiKit(makeTestKit());
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
});

describe('rox.interactive-answers directives and SDK-UI widgets', () => {
  it('renders callout, metric, progress, gauge, key-value, steps, badge, divider and blocks unsafe urls', () => {
    render(() => (
      <div>
        <MessageDirectiveView
          name="callout"
          attrs={{
            title: 'Notice',
            body: '<script>alert(1)</script>',
            tone: 'info',
          }}
          raw="::callout{}"
        />
        <MessageDirectiveView
          name="metric"
          attrs={{ label: 'Users', value: '42', delta: '+4', tone: 'good' }}
          raw="::metric{}"
        />
        <MessageDirectiveView
          name="badge"
          attrs={{ text: 'Ready', tone: 'good' }}
          raw="::badge{}"
        />
        <MessageDirectiveView
          name="progress"
          attrs={{ label: 'Sync', value: '3', max: '4' }}
          raw="::progress{}"
        />
        <MessageDirectiveView
          name="gauge"
          attrs={{ label: 'CPU', value: '50', max: '100', unit: '%' }}
          raw="::gauge{}"
        />
        <MessageDirectiveView
          name="divider"
          attrs={{ label: 'Section' }}
          raw="::divider{}"
        />
        <MessageDirectiveView
          name="key-value"
          attrs={{ title: 'Meta', entries: 'Owner=Core|Env=Prod' }}
          raw="::key-value{}"
        />
        <MessageDirectiveView
          name="steps"
          attrs={{ title: 'Plan', items: 'Build|Test|Ship' }}
          raw="::steps{}"
        />
        <MessageDirectiveView
          name="card"
          attrs={{ title: 'Blocked', url: 'http://insecure.example' }}
          raw="::card{}"
        />
        <MessageDirectiveView name="unknown" attrs={{}} raw="::unknown{x=1}" />
      </div>
    ));

    expect(document.querySelector('script')).toBeNull();
    expect(screen.getByText('<script>alert(1)</script>')).toBeTruthy();
    expect(screen.getByTestId('ext-ia-directive-metric').textContent).toContain(
      '42'
    );
    expect(screen.getByTestId('progress-pill').textContent).toBe('75%');
    expect(screen.getByTestId('ext-ia-directive-gauge').textContent).toContain(
      '50 %'
    );
    expect(screen.getByRole('separator').textContent).toContain('Section');
    expect(
      screen.getByTestId('ext-ia-directive-key-value').textContent
    ).toContain('Prod');
    expect(screen.getByTestId('ext-ia-directive-steps').textContent).toContain(
      '2. Test'
    );
    expect(screen.getByText('Blocked unsafe address')).toBeTruthy();
    expect(
      screen.getByTestId('ext-ia-directive-fallback').textContent
    ).toContain('::unknown{x=1}');
  });

  it('submits InteractiveChoiceWidget and InteractiveFormWidget via SDK UI controls', () => {
    const onChoice = vi.fn();
    const onForm = vi.fn();
    render(() => (
      <div>
        <InteractiveChoiceWidget
          prompt="Pick one"
          options={[
            { value: 'a', label: 'Alpha' },
            { value: 'b', label: 'Beta' },
          ]}
          onSubmit={onChoice}
        />
        <InteractiveFormWidget title="Preferences" onSubmit={onForm} />
      </div>
    ));

    fireEvent.click(screen.getByLabelText('Beta'));
    fireEvent.click(
      screen.getByTestId('ext-ia-choice').querySelector('button')!
    );
    expect(onChoice).toHaveBeenCalledWith(['b']);
    expect(screen.getByText('Selection recorded')).toBeTruthy();

    fireEvent.input(screen.getByLabelText('Optional note'), {
      target: { value: 'hello' },
    });
    fireEvent.click(screen.getByLabelText('Include summary'));
    fireEvent.input(screen.getByLabelText('Detail level'), {
      target: { value: '8' },
    });
    fireEvent.change(screen.getByLabelText('Response mode'), {
      target: { value: 'concise' },
    });
    fireEvent.click(screen.getByTestId('ext-ia-form').querySelector('button')!);
    expect(onForm).toHaveBeenCalledWith({
      note: 'hello',
      enabled: true,
      scale: 8,
      mode: 'concise',
    });
  });
});
