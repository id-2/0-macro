// Unit tests for `rox.agent-annotations`.
import type { Host } from '@rox-one/extension-sdk';
import {
  type ExtensionUiKit,
  getExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, waitFor } from '@solidjs/testing-library';
import { For, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import en from '../../lib/i18n/locales/en/extAgentAnnotations';
import extensionModule, {
  AnnotationsPanel,
  AnnotationsToolbar,
  type ElementAnnotationPin,
  filterPins,
  isSafePageUrl,
  isValidCssSelector,
} from './index';
import { PINS_STORAGE_KEY } from './model';

function installTestUiKit(): void {
  const base = getExtensionUiKit();
  const Box = (props: {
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
  const Card = Object.assign(Box, {
    Header: Box,
    Body: Box,
    Footer: Box,
    Media: Box,
  });
  const Panel = Object.assign(Box, {
    Header: Box,
    Toolbar: Box,
    Body: Box,
    Footer: Box,
  });
  const SelectRoot = Object.assign(
    (props: {
      options?: Array<{ value: string; label: string }>;
      'aria-label'?: string;
      onChange?: (opt: { value: string; label: string } | null) => void;
    }) => (
      <select
        aria-label={props['aria-label']}
        onChange={(e) => {
          const found =
            props.options?.find((o) => o.value === e.currentTarget.value) ??
            null;
          props.onChange?.(found);
        }}
      >
        <For each={props.options}>
          {(opt) => <option value={opt.value}>{opt.label}</option>}
        </For>
      </select>
    ),
    {
      Trigger: Box,
      Value: Box,
      Icon: Box,
      Content: Box,
      Listbox: Box,
    }
  );
  const kit: ExtensionUiKit = {
    ...base,
    Card,
    Panel,
    Surface: Box,
    Select: SelectRoot,
    Badge: (props: { children?: JSX.Element; 'data-testid'?: string }) => (
      <span data-testid={props['data-testid']}>{props.children}</span>
    ),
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
    Input: (props: {
      value?: string;
      placeholder?: string;
      'aria-label'?: string;
      'data-testid'?: string;
      onInput?: (e: InputEvent & { currentTarget: HTMLInputElement }) => void;
    }) => (
      <input
        value={props.value ?? ''}
        placeholder={props.placeholder}
        aria-label={props['aria-label']}
        data-testid={props['data-testid']}
        onInput={(e) => props.onInput?.(e)}
      />
    ),
    ToggleSwitch: (props: {
      checked?: boolean;
      label?: string;
      'aria-label'?: string;
      'data-testid'?: string;
      onChange?: (next: boolean) => void;
    }) => (
      <label>
        <input
          type="checkbox"
          checked={props.checked}
          aria-label={props['aria-label'] ?? props.label}
          data-testid={props['data-testid']}
          onChange={(e) => props.onChange?.(e.currentTarget.checked)}
        />
        <span>{props.label}</span>
      </label>
    ),
    TextField: Object.assign(
      (props: { onChange?: (v: string) => void; children?: JSX.Element }) => (
        <div
          onInput={(e) => {
            const target = e.target as HTMLInputElement | HTMLTextAreaElement;
            props.onChange?.(target.value);
          }}
        >
          {props.children}
        </div>
      ),
      {
        Label: (props: { children?: JSX.Element }) => (
          <span>{props.children}</span>
        ),
        TextArea: (props: {
          rows?: number;
          'aria-label'?: string;
          'data-testid'?: string;
        }) => (
          <textarea
            rows={props.rows}
            aria-label={props['aria-label']}
            data-testid={props['data-testid']}
          />
        ),
      }
    ),
    EmptyStatePanel: (props: { title?: string; description?: string }) => (
      <div>
        <span>{props.title}</span>
        <span>{props.description}</span>
      </div>
    ),
  };
  registerExtensionUiKit(kit);
}

function makeFakeHost(
  initial: Record<string, unknown> = {},
  granted: string[] = ['sessions.read']
): {
  host: Host;
  store: Map<string, unknown>;
  openSpy: ReturnType<typeof vi.fn>;
} {
  const store = new Map<string, unknown>(Object.entries(initial));
  const openSpy = vi.fn(async () => {});
  const controller = new AbortController();
  const dict = en as Record<string, string>;
  const host: Host = {
    context: {
      packageId: 'rox.agent-annotations',
      version: '0.1.0',
      profileId: 'p1',
      installId: 'i1',
      locale: 'en',
      signal: controller.signal,
    },
    ui: {
      open: openSpy,
      toast: vi.fn(),
      t: (key, values) => {
        let text = dict[key] ?? key;
        if (values) {
          for (const [k, v] of Object.entries(values)) {
            text = text.replace(`{{${k}}}`, String(v));
          }
        }
        return text;
      },
      openBeside: vi.fn(async () => {}),
    },
    data: {} as Host['data'],
    storage: {
      get: async <T,>(key: string) =>
        store.has(key)
          ? { value: store.get(key) as T, revision: 1 }
          : undefined,
      set: async (key: string, value: unknown) => {
        store.set(key, value);
        return { revision: 2 };
      },
      delete: async (key: string) => {
        store.delete(key);
      },
      list: async () => Array.from(store.keys()),
    },
    permissions: {
      has: (cap) => granted.includes(cap),
      onChange: () => () => {},
    },
    settings: {
      get: () => 'info' as never,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
  return { host, store, openSpy };
}

beforeEach(() => {
  installTestUiKit();
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
});

describe('rox.agent-annotations', () => {
  it('validates safe page URLs and CSS selectors', () => {
    expect(isSafePageUrl('https://example.com/page')).toBe(true);
    expect(isSafePageUrl('http://127.0.0.1:3000/test')).toBe(true);
    expect(isSafePageUrl('http://example.com/insecure')).toBe(false);
    expect(isSafePageUrl('javascript:alert(1)')).toBe(false);
    expect(isSafePageUrl('data:text/html,hi')).toBe(false);

    expect(isValidCssSelector('#hero .cta[data-id="main"]')).toBe(true);
    expect(isValidCssSelector('[data-id="unclosed')).toBe(false);
    expect(isValidCssSelector('div > span)')).toBe(false);
    expect(isValidCssSelector('<script>alert(1)</script>')).toBe(false);
  });

  it('renders browser toolbar pin count and opens panel', async () => {
    const pins: ElementAnnotationPin[] = [
      {
        id: 'pin-1',
        targetUrl: 'https://example.com/a',
        selector: '#nav',
        comment: 'Check contrast',
        severity: 'warning',
        tags: ['a11y'],
        status: 'open',
        createdAt: '2026-12-21T00:00:00Z',
        updatedAt: '2026-12-21T00:00:00Z',
      },
    ];
    const { host, openSpy } = makeFakeHost({ [PINS_STORAGE_KEY]: pins });
    const view = render(() => (
      <AnnotationsToolbar
        host={host}
        slot="browser-toolbar-action"
        props={{ targetUrl: 'https://example.com/a' }}
      />
    ));

    await waitFor(() => {
      expect(
        view.getByTestId('agent-annotations-toolbar-count').textContent
      ).toBe('Pins: 1');
    });
    fireEvent.click(view.getByTestId('agent-annotations-toolbar-pin'));
    expect(openSpy).toHaveBeenCalledWith('annotations-panel');
  });

  it('creates pins, rejects unsafe inputs, edits comments, and toggles status', async () => {
    const { host, store } = makeFakeHost();
    const view = render(() => <AnnotationsPanel host={host} />);

    fireEvent.input(view.getByTestId('annotations-input-url'), {
      target: { value: 'javascript:alert(1)' },
    });
    fireEvent.input(view.getByTestId('annotations-input-selector'), {
      target: { value: '.btn' },
    });
    fireEvent.input(view.getByTestId('annotations-input-comment'), {
      target: { value: 'Fix alignment' },
    });
    fireEvent.click(view.getByTestId('annotations-btn-create'));
    expect(view.getByTestId('agent-annotations-error').textContent).toContain(
      'https://'
    );

    fireEvent.input(view.getByTestId('annotations-input-url'), {
      target: { value: 'https://example.com/app' },
    });
    fireEvent.input(view.getByTestId('annotations-input-selector'), {
      target: { value: '[unclosed' },
    });
    fireEvent.click(view.getByTestId('annotations-btn-create'));
    expect(view.getByTestId('agent-annotations-error').textContent).toContain(
      'CSS selector'
    );

    fireEvent.input(view.getByTestId('annotations-input-selector'), {
      target: { value: '.card[data-active="true"]' },
    });
    fireEvent.input(view.getByTestId('annotations-input-tags'), {
      target: { value: 'layout, a11y' },
    });
    fireEvent.click(view.getByTestId('annotations-btn-create'));

    await waitFor(() => {
      const saved = store.get(PINS_STORAGE_KEY) as ElementAnnotationPin[];
      expect(saved).toHaveLength(1);
      expect(saved[0].tags).toEqual(['layout', 'a11y']);
    });

    const id = (store.get(PINS_STORAGE_KEY) as ElementAnnotationPin[])[0].id;
    fireEvent.click(view.getByTestId(`annotation-edit-btn-${id}`));
    fireEvent.input(view.getByTestId(`annotation-edit-input-${id}`), {
      target: { value: 'Updated spacing note' },
    });
    fireEvent.click(view.getByTestId(`annotation-save-btn-${id}`));
    await waitFor(() => {
      const saved = store.get(PINS_STORAGE_KEY) as ElementAnnotationPin[];
      expect(saved[0].comment).toBe('Updated spacing note');
    });

    fireEvent.click(view.getByTestId(`annotation-resolve-toggle-${id}`));
    await waitFor(() => {
      const saved = store.get(PINS_STORAGE_KEY) as ElementAnnotationPin[];
      expect(saved[0].status).toBe('resolved');
      expect(filterPins(saved, 'info', 'a11y')).toHaveLength(1);
    });
  });

  it('reports revoked sessions.read in diagnose', async () => {
    expect(await extensionModule.diagnose?.(makeFakeHost().host)).toEqual([]);
    expect(await extensionModule.diagnose?.(makeFakeHost({}, []).host)).toEqual(
      [
        {
          code: 'missing_sessions_read',
          messageKey: 'diag_missing_sessions_read',
        },
      ]
    );
  });
});
