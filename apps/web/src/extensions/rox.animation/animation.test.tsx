// Unit tests for `rox.animation`.
import type { Host } from '@rox-one/extension-sdk';
import {
  type ExtensionUiKit,
  getExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, waitFor } from '@solidjs/testing-library';
import type { JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import en from '../../lib/i18n/locales/en/extAnimation';
import extensionModule, {
  AnimationStudioPanel,
  DEFAULT_SCENE_DOCUMENT,
  exportSceneHtml,
  SceneDirectiveView,
  validateSceneJson,
  validateScenePath,
} from './index';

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
  const SliderRoot = Object.assign(
    (props: {
      value?: number[];
      minValue?: number;
      maxValue?: number;
      'aria-label'?: string;
      'data-testid'?: string;
      onChange?: (values: number[]) => void;
    }) => (
      <input
        type="range"
        min={props.minValue}
        max={props.maxValue}
        value={props.value?.[0] ?? 1}
        aria-label={props['aria-label']}
        data-testid={props['data-testid']}
        onInput={(e) => props.onChange?.([Number(e.currentTarget.value)])}
      />
    ),
    {
      Track: Box,
      Fill: Box,
      Thumb: Box,
      Input: () => null,
    }
  );
  const kit: ExtensionUiKit = {
    ...base,
    Card,
    Panel,
    Surface: Box,
    Slider: SliderRoot,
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
    TextField: Object.assign(
      (props: { onChange?: (v: string) => void; children?: JSX.Element }) => (
        <div
          onInput={(e) => {
            const target = e.target as HTMLTextAreaElement;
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
    EmptyStatePanel: (props: { title?: string }) => <div>{props.title}</div>,
  };
  registerExtensionUiKit(kit);
}

function makeFakeHost(granted: string[] = ['messages.read']): {
  host: Host;
  openSpy: ReturnType<typeof vi.fn>;
} {
  const openSpy = vi.fn(async () => {});
  const controller = new AbortController();
  const dict = en as Record<string, string>;
  const host: Host = {
    context: {
      packageId: 'rox.animation',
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
      get: async () => undefined,
      set: async () => ({ revision: 1 }),
      delete: async () => {},
      list: async () => [],
    },
    permissions: {
      has: (cap) => granted.includes(cap),
      onChange: () => () => {},
    },
    settings: {
      get: () => 2000 as never,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
  return { host, openSpy };
}

beforeEach(() => {
  installTestUiKit();
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
});

describe('rox.animation', () => {
  it('validates scene paths and JSON payloads strictly', () => {
    expect(validateScenePath('docs/flow.scene.json')).toBe(
      'docs/flow.scene.json'
    );
    expect(validateScenePath('../secret.scene.json')).toBeNull();
    expect(validateScenePath('/abs/flow.scene.json')).toBeNull();
    expect(validateScenePath('javascript:alert(1).scene.json')).toBeNull();
    expect(validateScenePath('docs/flow.json')).toBeNull();

    expect(validateSceneJson(JSON.stringify(DEFAULT_SCENE_DOCUMENT)).ok).toBe(
      true
    );
    expect(validateSceneJson('{bad').ok).toBe(false);
    expect(
      validateSceneJson(
        JSON.stringify({
          ...DEFAULT_SCENE_DOCUMENT,
          edges: [{ id: 'e1', from: 'missing', to: 'client' }],
        })
      ).ok
    ).toBe(false);
    expect(
      validateSceneJson(
        JSON.stringify({
          ...DEFAULT_SCENE_DOCUMENT,
          nodes: [
            { id: 'dup', label: 'A', x: 0, y: 0 },
            { id: 'dup', label: 'B', x: 10, y: 10 },
          ],
        })
      ).ok
    ).toBe(false);
  });

  it('exports zero-CDN standalone HTML with strict CSP and XSS escaping', () => {
    const evilScene = {
      ...DEFAULT_SCENE_DOCUMENT,
      title: '<script>alert(1)</script>',
      nodes: [
        {
          ...DEFAULT_SCENE_DOCUMENT.nodes[0],
          label: '</script><img src=x onerror=alert(1)>',
        },
      ],
      edges: [],
      steps: [
        {
          id: 's1',
          title: 'Step <b>1</b>',
          caption: 'No raw HTML allowed',
          activeNodeIds: ['client'],
          activeEdgeIds: [],
        },
      ],
    };
    const html = exportSceneHtml(evilScene);
    expect(html).toContain('Content-Security-Policy');
    expect(html).toContain("default-src 'none'");
    expect(html).not.toContain('<script>alert(1)</script>');
    expect(html).not.toContain('</script><img');
    expect(html).not.toContain('https://');
    expect(html).not.toMatch(/src\s*=\s*["']https?:/i);
    expect(html).not.toMatch(/href\s*=\s*["']https?:/i);
    expect(html).not.toMatch(/url\(\s*["']?https?:/i);
  });

  it('renders scene directive safely and blocks traversal paths', () => {
    const { host } = makeFakeHost();
    const okView = render(() => (
      <SceneDirectiveView
        host={host}
        slot="message-directive"
        props={{
          name: 'scene',
          attrs: { file: 'docs/flow.scene.json', height: '480' },
          raw: '::scene{file="docs/flow.scene.json" height=480}',
        }}
      />
    ));
    expect(okView.getByTestId('animation-svg')).toBeTruthy();

    const badView = render(() => (
      <SceneDirectiveView
        host={host}
        slot="message-directive"
        props={{
          name: 'scene',
          attrs: { file: '../evil.scene.json' },
          raw: '::scene{file="../evil.scene.json"}',
        }}
      />
    ));
    expect(badView.getByTestId('scene-directive-error')).toBeTruthy();
  });

  it('scrubs steps, toggles playback, exports HTML, and handles invalid JSON', async () => {
    const { host } = makeFakeHost();
    const view = render(() => <AnimationStudioPanel host={host} />);

    expect(view.getByTestId('animation-step').textContent).toBe('Step 1 of 3');
    fireEvent.click(view.getByTestId('animation-btn-next'));
    expect(view.getByTestId('animation-step').textContent).toBe('Step 2 of 3');

    fireEvent.input(view.getByTestId('animation-scrubber'), {
      target: { value: '3' },
    });
    expect(view.getByTestId('animation-step').textContent).toBe('Step 3 of 3');

    fireEvent.click(view.getByTestId('animation-btn-play'));
    expect(view.getByTestId('animation-btn-play').textContent).toBe('Pause');
    fireEvent.click(view.getByTestId('animation-btn-play'));
    expect(view.getByTestId('animation-btn-play').textContent).toBe('Play');

    fireEvent.click(view.getByTestId('animation-btn-export'));
    await waitFor(() => {
      expect(view.getByTestId('animation-export-status').textContent).toContain(
        'zero CDN'
      );
    });

    fireEvent.input(view.getByTestId('animation-json-editor'), {
      target: { value: '{broken' },
    });
    expect(view.getByTestId('animation-errors')).toBeTruthy();
  });

  it('reports revoked messages.read in diagnose', async () => {
    expect(await extensionModule.diagnose?.(makeFakeHost().host)).toEqual([]);
    expect(await extensionModule.diagnose?.(makeFakeHost([]).host)).toEqual([
      {
        code: 'missing_messages_read',
        messageKey: 'diag_missing_messages_read',
      },
    ]);
  });
});
