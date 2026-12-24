// Unit tests for `rox.agentation`.
import type { Host } from '@rox-one/extension-sdk';
import {
  type ExtensionUiKit,
  getExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, waitFor } from '@solidjs/testing-library';
import { createSignal, For, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import en from '../../lib/i18n/locales/en/extAgentation';
import extensionModule, {
  AgentationOverlay,
  AgentationPanel,
  createAnnotationRecord,
  isSafeComponentPath,
  isSafeRoute,
  isSafeSelector,
  type UiAnnotation,
} from './index';
import { ANNOTATIONS_KEY } from './model';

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
  const TextField = Object.assign(Box, {
    Label: (props: { children?: JSX.Element }) => <span>{props.children}</span>,
    Input: (props: {
      value?: string;
      'aria-label'?: string;
      'data-testid'?: string;
      onInput?: (e: InputEvent & { currentTarget: HTMLInputElement }) => void;
    }) => (
      <input
        value={props.value ?? ''}
        aria-label={props['aria-label']}
        data-testid={props['data-testid']}
        onInput={(e) => props.onInput?.(e)}
      />
    ),
    TextArea: (props: {
      value?: string;
      'aria-label'?: string;
      'data-testid'?: string;
      onInput?: (
        e: InputEvent & { currentTarget: HTMLTextAreaElement }
      ) => void;
      rows?: number;
    }) => {
      const [val, setVal] = createSignal(props.value ?? '');
      return (
        <textarea
          rows={props.rows}
          aria-label={props['aria-label']}
          data-testid={props['data-testid']}
          value={val()}
          onInput={(e) => {
            setVal(e.currentTarget.value);
            props.onInput?.(e);
          }}
        />
      );
    },
  });
  const kit: ExtensionUiKit = {
    ...base,
    Card,
    Panel,
    Surface: Box,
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
    Tabs: (props: {
      options?: Array<{ value: string; label: string }>;
      onChange?: (next: string) => void;
    }) => (
      <div>
        <For each={props.options}>
          {(opt) => (
            <button type="button" onClick={() => props.onChange?.(opt.value)}>
              {opt.label}
            </button>
          )}
        </For>
      </div>
    ),
    TextField: Object.assign(
      (props: {
        value?: string;
        onChange?: (v: string) => void;
        children?: JSX.Element;
      }) => (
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
        Label: TextField.Label,
        Input: TextField.Input,
        TextArea: TextField.TextArea,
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
  granted: string[] = ['sessions.read', 'documents.read']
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
      packageId: 'rox.agentation',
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
      get: () => false as never,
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

describe('rox.agentation', () => {
  it('validates route, selector, and component path', () => {
    expect(isSafeRoute('/workspace/settings')).toBe(true);
    expect(isSafeRoute('//evil.example')).toBe(false);
    expect(isSafeRoute('javascript:alert(1)')).toBe(false);
    expect(isSafeSelector('[data-slot="toolbar"]')).toBe(true);
    expect(isSafeSelector('<script>alert(1)</script>')).toBe(false);
    expect(isSafeComponentPath('apps/web/src/Toolbar.tsx')).toBe(true);
    expect(isSafeComponentPath('../secret')).toBe(false);

    const invalid = createAnnotationRecord({
      route: 'bad',
      selector: '.btn',
      componentPath: 'src/A.tsx',
      comment: 'Fix padding',
    });
    expect(invalid.ok).toBe(false);
  });

  it('renders overlay, toggles watch mode, and opens panel', async () => {
    const seed: UiAnnotation[] = [
      {
        id: 'ann-1',
        route: '/home',
        selector: '.hero',
        componentPath: 'src/Hero.tsx',
        comment: 'Tighten spacing',
        status: 'pending',
        createdAt: '2026-12-21T00:00:00Z',
        updatedAt: '2026-12-21T00:00:00Z',
        replies: [],
      },
    ];
    const { host, openSpy } = makeFakeHost({ [ANNOTATIONS_KEY]: seed });
    const view = render(() => (
      <AgentationOverlay host={host} slot="app-overlay" props={{}} />
    ));

    await waitFor(() => {
      expect(view.getByTestId('agentation-overlay-pending').textContent).toBe(
        'Pending: 1'
      );
    });
    fireEvent.click(view.getByTestId('agentation-overlay-toggle'));
    await waitFor(() => {
      expect(
        view.getByTestId('agentation-overlay-watch-badge').textContent
      ).toBe('Watching');
    });
    fireEvent.click(view.getByTestId('agentation-overlay-open'));
    expect(openSpy).toHaveBeenCalledWith('agentation-panel');
  });

  it('adds annotation, transitions status, and appends reply in panel', async () => {
    const { host, store } = makeFakeHost();
    const view = render(() => <AgentationPanel host={host} />);

    fireEvent.input(view.getByTestId('agentation-input-route'), {
      target: { value: 'invalid' },
    });
    fireEvent.click(view.getByTestId('agentation-btn-add'));
    expect(view.getByTestId('agentation-error').textContent).toContain(
      'starting with /'
    );

    fireEvent.input(view.getByTestId('agentation-input-route'), {
      target: { value: '/docs' },
    });
    fireEvent.input(view.getByTestId('agentation-input-selector'), {
      target: { value: '.header' },
    });
    fireEvent.input(view.getByTestId('agentation-input-component'), {
      target: { value: 'apps/web/src/Header.tsx' },
    });
    fireEvent.input(view.getByTestId('agentation-input-comment'), {
      target: { value: 'Header wraps on narrow width' },
    });
    fireEvent.click(view.getByTestId('agentation-btn-add'));

    await waitFor(() => {
      const saved = store.get(ANNOTATIONS_KEY) as UiAnnotation[];
      expect(saved).toHaveLength(1);
      expect(saved[0].status).toBe('pending');
    });

    const id = (store.get(ANNOTATIONS_KEY) as UiAnnotation[])[0].id;
    fireEvent.click(view.getByTestId(`agentation-ack-${id}`));
    await waitFor(() => {
      expect(view.getByTestId(`agentation-status-${id}`).textContent).toBe(
        'Acknowledged'
      );
    });

    fireEvent.input(view.getByTestId(`agentation-reply-input-${id}`), {
      target: { value: 'Adjusting flex wrap now' },
    });
    fireEvent.click(view.getByTestId(`agentation-reply-btn-${id}`));
    await waitFor(() => {
      const saved = store.get(ANNOTATIONS_KEY) as UiAnnotation[];
      expect(saved[0].replies).toHaveLength(1);
    });

    fireEvent.click(view.getByTestId(`agentation-resolve-${id}`));
    await waitFor(() => {
      expect(view.getByTestId(`agentation-status-${id}`).textContent).toBe(
        'Resolved'
      );
    });
  });

  it('reports revoked sessions.read in diagnose', async () => {
    const ok = makeFakeHost();
    expect(await extensionModule.diagnose?.(ok.host)).toEqual([]);
    const missing = makeFakeHost({}, []);
    expect(await extensionModule.diagnose?.(missing.host)).toEqual([
      {
        code: 'missing_sessions_read',
        messageKey: 'diag_missing_sessions_read',
      },
    ]);
  });
});
