import type {
  ExtensionManifest,
  Host,
  StyleSlotHandler,
} from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import type { JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import mod from './index';
import {
  buildSnippetTokens,
  isSafeSnippetValue,
  normalizeSnippetsSettings,
  SNIPPET_ALLOWED_TOKENS,
} from './model';
import manifest from './rox-extension.json';
import { SettingsPage } from './views';

function makeTestKit(): ExtensionUiKit {
  const passThrough = (props: {
    children?: JSX.Element;
    class?: string;
    'data-testid'?: string;
  }) => (
    <div class={props.class} data-testid={props['data-testid']}>
      {props.children}
    </div>
  );
  const card = Object.assign(passThrough, {
    Header: passThrough,
    Title: passThrough,
    Description: passThrough,
    Body: passThrough,
    Footer: passThrough,
  });
  return {
    Card: card,
    Panel: passThrough,
    Surface: passThrough,
    Button: passThrough,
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
    Select: passThrough,
    Checkbox: passThrough,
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
    Slider: passThrough,
    Tabs: passThrough,
    TabSelector: passThrough,
    Dialog: passThrough,
    ConfirmDialog: passThrough,
    Dropdown: passThrough,
    Tooltip: passThrough,
    HoverCard: passThrough,
    Badge: passThrough,
    CountBadge: passThrough,
    ProgressRing: passThrough,
    ProgressPill: passThrough,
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

describe('rox.css-snippets', () => {
  it('validates snippet values strictly and ignores unsafe overrides', async () => {
    expect(manifest.manifestVersion).toBe('0.2');
    expect(manifest.execution.server).toBe(false);
    expect(manifest.permissions).toEqual([]);

    const slot = manifest.contributions.find((c) => c.kind === 'styleSlot');
    expect(slot?.allowedTokens).toEqual([...SNIPPET_ALLOWED_TOKENS]);
    expect('tokens' in (slot ?? {})).toBe(false);

    const unsafeValues = [
      '',
      '   ',
      'url(https://evil.example/x.css)',
      'expression(alert(1))',
      '@import "bad.css"',
      'javascript:alert(1)',
      '12px; color: red',
      '12px { }',
      '12px <script>',
      '12px > 0',
      '12px \\00',
      'x'.repeat(129),
    ];
    for (const bad of unsafeValues) {
      expect(isSafeSnippetValue(bad)).toBe(false);
    }
    expect(isSafeSnippetValue('14px')).toBe(true);
    expect(isSafeSnippetValue('1px solid var(--rox-edge)')).toBe(true);
    expect(isSafeSnippetValue('x'.repeat(128))).toBe(true);

    const tokens = buildSnippetTokens(
      normalizeSnippetsSettings({
        'rounded-bubbles': false,
        'compact-density': true,
        'framed-bubbles': false,
        'crisp-code-radius': true,
        'custom-radius': 'url(evil)',
      })
    );
    expect(tokens['--rox-chat-radius']).toBe('10px');
    expect(tokens['--rox-chat-density-gap']).toBe('0.375rem');
    expect(tokens['--rox-ext-bubble-border']).toBe('1px solid transparent');
    expect(tokens['--rox-ext-code-radius']).toBe('4px');

    const handler = mod.handlers['chatSnippetStyles'] as StyleSlotHandler;
    const fakeHost = {
      settings: {
        get: (key: string) => (key === 'custom-radius' ? '22px' : undefined),
      },
    } as unknown as Host;
    expect(
      handler(fakeHost, { slot: 'chat-surface' })['--rox-chat-radius']
    ).toBe('22px');

    const th = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: mod,
    });
    await th.activate();
    expect(th.registrations().styleSlot).toBe(1);
    expect(th.registrations().settingsPage).toBe(1);
    await th.deactivate();
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);
  });

  it('toggles snippets and flags unsafe custom CSS inputs inline', () => {
    const store = new Map<string, unknown>([
      ['rounded-bubbles', true],
      ['compact-density', false],
      ['framed-bubbles', true],
      ['crisp-code-radius', false],
      ['custom-radius', ''],
    ]);
    const fakeHost = {
      context: { signal: new AbortController().signal },
      settings: {
        get: (key: string) => store.get(key),
        set: async (key: string, value: unknown) => {
          store.set(key, value);
        },
        onChange: () => () => {},
      },
      ui: { t: (key: string) => key },
    } as never;

    render(() => <SettingsPage host={fakeHost} />);
    fireEvent.click(screen.getByLabelText('setting_compact-density_label'));
    expect(store.get('compact-density')).toBe(true);

    const input = screen.getByLabelText('setting_custom-radius_label');
    fireEvent.input(input, { target: { value: 'url(evil)' } });
    expect(screen.getByTestId('css-snippets-error').textContent).toBe(
      'error_unsafe_value'
    );
    expect(store.get('custom-radius')).toBe('');

    fireEvent.input(input, { target: { value: '16px' } });
    expect(screen.queryByTestId('css-snippets-error')).toBeNull();
    expect(store.get('custom-radius')).toBe('16px');
  });
});
