// Unit tests for `rox.references`.
import type { Host } from '@rox-one/extension-sdk';
import {
  type ExtensionUiKit,
  getExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, waitFor } from '@solidjs/testing-library';
import { For, type JSX, Show } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import en from '../../lib/i18n/locales/en/extReferences';
import extensionModule, {
  isAllowedReferenceUrl,
  type ReferenceItem,
  ReferencesInspector,
  ReferencesPanel,
} from './index';
import { REFERENCES_STORAGE_KEY } from './model';

function installTestUiKit(): void {
  const base = getExtensionUiKit();
  const Box = (props: {
    children?: JSX.Element;
    class?: string;
    'data-testid'?: string;
  }) => (
    <div class={props.class} data-testid={props['data-testid']}>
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
  const Dialog = Object.assign(
    (props: {
      open?: boolean;
      onOpenChange?: (open: boolean) => void;
      children?: JSX.Element;
    }) => <Show when={props.open}>{props.children}</Show>,
    {
      Title: (props: { children?: JSX.Element }) => <h2>{props.children}</h2>,
      Description: (props: { children?: JSX.Element }) => (
        <p>{props.children}</p>
      ),
      CloseButton: () => <button type="button">x</button>,
      Footer: Box,
    }
  );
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
    Dialog,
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
      (props: { onChange?: (v: string) => void; children?: JSX.Element }) => (
        <div
          onInput={(e) => {
            const target = e.target as HTMLInputElement;
            props.onChange?.(target.value);
          }}
        >
          {props.children}
        </div>
      ),
      {
        Input: (props: {
          placeholder?: string;
          'aria-label'?: string;
          'data-testid'?: string;
        }) => (
          <input
            placeholder={props.placeholder}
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
  granted: string[] = ['projects.read', 'documents.read']
): { host: Host; store: Map<string, unknown> } {
  const store = new Map<string, unknown>(Object.entries(initial));
  const controller = new AbortController();
  const dict = en as Record<string, string>;
  const host: Host = {
    context: {
      packageId: 'rox.references',
      version: '0.1.0',
      profileId: 'p1',
      installId: 'i1',
      locale: 'en',
      signal: controller.signal,
    },
    ui: {
      open: vi.fn(async () => {}),
      toast: vi.fn(),
      t: (key) => dict[key] ?? key,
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
      get: () => true as never,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
  return { host, store };
}

beforeEach(() => {
  installTestUiKit();
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
});

describe('rox.references', () => {
  it('enforces strict https-only public URLs', () => {
    expect(isAllowedReferenceUrl('https://images.example.com/poster.png')).toBe(
      true
    );
    const blocked = [
      'http://images.example.com/a.png',
      'javascript:alert(1)',
      'data:image/png;base64,AAAA',
      'file:///etc/passwd',
      'ftp://example.com/a.png',
      'blob:https://example.com/123',
      '//images.example.com/a.png',
      'https://user:pass@images.example.com/a.png',
      'https://localhost/a.png',
      'https://app.local/a.png',
      'https://service.internal/a.png',
      'https://metadata.google.internal/computeMetadata/v1/',
      'https://127.0.0.1/a.png',
      'https://10.0.0.1/a.png',
      'https://172.16.5.4/a.png',
      'https://192.168.1.10/a.png',
      'https://169.254.169.254/latest/meta-data/',
      'https://0.0.0.0/a.png',
      'https://100.64.0.1/a.png',
      'https://[::1]/a.png',
      'https://[fe80::1]/a.png',
      'https://[fc00::1]/a.png',
      'https://[::ffff:127.0.0.1]/a.png',
      'https://2130706433/a.png',
      'https://0x7f000001/a.png',
      'https://0177.0.0.1/a.png',
    ];
    for (const url of blocked) {
      expect(isAllowedReferenceUrl(url), `expected blocked: ${url}`).toBe(
        false
      );
    }
  });

  it('adds references, rejects unsafe urls, toggles pins, and opens lightbox', async () => {
    const { host, store } = makeFakeHost();
    const view = render(() => <ReferencesPanel host={host} />);

    fireEvent.input(view.getByTestId('references-input-title'), {
      target: { value: 'Bad ref' },
    });
    fireEvent.input(view.getByTestId('references-input-url'), {
      target: { value: 'http://169.254.169.254/meta.png' },
    });
    fireEvent.click(view.getByTestId('references-btn-add'));
    expect(view.getByTestId('references-error').textContent).toContain(
      'https://'
    );

    fireEvent.input(view.getByTestId('references-input-title'), {
      target: { value: 'Swiss Poster' },
    });
    fireEvent.input(view.getByTestId('references-input-url'), {
      target: { value: 'https://cdn.example.com/swiss.png' },
    });
    fireEvent.input(view.getByTestId('references-input-tags'), {
      target: { value: 'grid, poster' },
    });
    fireEvent.click(view.getByTestId('references-btn-add'));

    await waitFor(() => {
      const saved = store.get(REFERENCES_STORAGE_KEY) as ReferenceItem[];
      expect(saved).toHaveLength(1);
    });

    const id = (store.get(REFERENCES_STORAGE_KEY) as ReferenceItem[])[0].id;
    fireEvent.click(view.getByTestId(`reference-pin-btn-${id}`));
    await waitFor(() => {
      const saved = store.get(REFERENCES_STORAGE_KEY) as ReferenceItem[];
      expect(saved[0].pinned).toBe(true);
    });

    fireEvent.click(view.getByTestId(`reference-preview-btn-${id}`));
    await waitFor(() => {
      expect(view.getByTestId('references-lightbox')).toBeTruthy();
    });
  });

  it('refuses rendering tampered unsafe image URLs and shows inspector pinned items', async () => {
    const seed: ReferenceItem[] = [
      {
        id: 'tampered',
        title: 'Tampered',
        imageUrl: 'javascript:alert(1)',
        note: '',
        tags: [],
        pinned: true,
        targetId: 'proj-1',
        createdAt: '2026-12-21T00:00:00Z',
      },
      {
        id: 'valid',
        title: 'Valid Pin',
        imageUrl: 'https://cdn.example.com/valid.png',
        note: '',
        tags: [],
        pinned: true,
        targetId: 'proj-1',
        createdAt: '2026-12-21T00:00:00Z',
      },
    ];
    const { host } = makeFakeHost({ [REFERENCES_STORAGE_KEY]: seed });
    const panel = render(() => <ReferencesPanel host={host} />);
    await waitFor(() => {
      expect(panel.container.querySelectorAll('img')).toHaveLength(1);
    });

    const inspector = render(() => (
      <ReferencesInspector
        host={host}
        slot="pane-inspector-section"
        props={{ target: { type: 'project', id: 'proj-1', title: 'Brand' } }}
      />
    ));
    await waitFor(() => {
      expect(
        inspector.getByTestId('references-inspector').textContent
      ).toContain('Valid Pin');
    });
  });

  it('reports revoked permissions in diagnose', async () => {
    expect(await extensionModule.diagnose?.(makeFakeHost().host)).toEqual([]);
    const issues = await extensionModule.diagnose?.(makeFakeHost({}, []).host);
    expect(issues).toHaveLength(2);
  });
});
