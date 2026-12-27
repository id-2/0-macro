import { describe, expect, it } from 'bun:test';
import {
  SANDBOX_CHANNEL,
  SANDBOX_MAX_UI_DEPTH,
  SANDBOX_MAX_UI_NODES,
  SANDBOX_PROTOCOL_VERSION,
  SANDBOX_UI_NODE_KINDS,
  type SandboxMessageEndpoint,
  type SandboxUiNode,
  validateSandboxUiNode,
} from '../src/sandbox/protocol';
import { exposeWorkerExtension } from '../src/sandbox/worker-guest';

const SAMPLE_NODES: readonly SandboxUiNode[] = [
  { kind: 'empty' },
  { kind: 'text', text: 'Hello', tone: 'accent', mono: true },
  { kind: 'badge', label: 'New', tone: 'positive' },
  {
    kind: 'stack',
    direction: 'column',
    gap: 'sm',
    children: [{ kind: 'empty' }],
  },
  {
    kind: 'card',
    title: 'Card',
    subtitle: 'Sub',
    children: [{ kind: 'empty' }],
  },
  { kind: 'keyValue', items: [{ label: 'K', value: 'V' }] },
  { kind: 'link', label: 'Docs', href: 'https://example.com/docs' },
  { kind: 'button', label: 'Run', actionId: 'run-it' },
  {
    kind: 'row',
    gap: 'md',
    align: 'center',
    justify: 'between',
    wrap: true,
    children: [{ kind: 'empty' }],
  },
  { kind: 'grid', columns: 2, gap: 'sm', children: [{ kind: 'empty' }] },
  {
    kind: 'tabs',
    label: 'Views',
    activeId: 'a',
    items: [{ id: 'a', label: 'One', badge: '2', content: { kind: 'empty' } }],
  },
  {
    kind: 'table',
    caption: 'Summary',
    columns: [{ key: 'name', label: 'Name', align: 'left' }],
    rows: [{ name: 'Alpha' }],
  },
  {
    kind: 'metric',
    label: 'Latency',
    value: '12 ms',
    delta: '-3%',
    tone: 'positive',
  },
  { kind: 'progress', label: 'Build', value: 60, max: 100, showPercent: true },
  { kind: 'gauge', label: 'Load', value: 0.5, min: 0, max: 1, unit: 'cpu' },
  {
    kind: 'chart',
    title: 'Throughput',
    mark: 'bar',
    xLabel: 'day',
    series: [{ name: 'req', points: [{ x: 'Mon', y: 12 }] }],
    stack: false,
  },
  { kind: 'code', code: 'const x = 1;', language: 'ts', filename: 'x.ts' },
  {
    kind: 'diff',
    patch: '--- a/x.ts\n+++ b/x.ts\n@@ -1 +1 @@\n-1\n+2\n',
    files: [{ path: 'x.ts', kind: 'modified', additions: 1, deletions: 1 }],
    diffStyle: 'unified',
  },
  {
    kind: 'list',
    ordered: true,
    items: [{ id: 'i1', title: 'Item', detail: 'Detail', badge: '1' }],
  },
  { kind: 'input', fieldId: 'q', label: 'Query', placeholder: 'Search' },
  {
    kind: 'select',
    fieldId: 'env',
    label: 'Env',
    value: 'prod',
    options: [{ value: 'prod', label: 'Production' }],
  },
  { kind: 'toggle', fieldId: 'enabled', label: 'Enabled', checked: true },
  {
    kind: 'slider',
    fieldId: 'limit',
    label: 'Limit',
    value: 10,
    min: 0,
    max: 20,
  },
  {
    kind: 'callout',
    title: 'Heads up',
    text: 'Read carefully',
    tone: 'warning',
  },
  { kind: 'divider', label: 'Section' },
  {
    kind: 'details',
    summary: 'More',
    defaultOpen: false,
    children: [{ kind: 'empty' }],
  },
  { kind: 'steps', items: [{ id: 's1', title: 'Init', status: 'done' }] },
  { kind: 'timeline', items: [{ id: 't1', time: '12:00', title: 'Start' }] },
  { kind: 'markdown', text: '# Title\n\nA [link](https://example.com).' },
  {
    kind: 'image',
    src: 'https://example.com/img.png',
    alt: 'Preview',
    aspect: 'video',
  },
  { kind: 'icon', name: 'sparkle', label: 'AI', tone: 'accent', size: 'sm' },
];

describe('validateSandboxUiNode', () => {
  it('accepts all 31 supported SandboxUiNode kinds', () => {
    expect(SANDBOX_UI_NODE_KINDS.length).toBeGreaterThanOrEqual(28);
    expect(SAMPLE_NODES.map((n) => n.kind).sort()).toEqual(
      [...SANDBOX_UI_NODE_KINDS].sort()
    );
    for (const node of SAMPLE_NODES) {
      const result = validateSandboxUiNode(node);
      expect(result.ok).toBe(true);
    }
  });

  it('rejects raw HTML, style, and prototype keys at root or nested levels', () => {
    for (const key of [
      'html',
      'innerHTML',
      'outerHTML',
      'dangerouslySetInnerHTML',
      'style',
    ]) {
      const res = validateSandboxUiNode({
        kind: 'text',
        text: 'x',
        [key]: 'bad',
      });
      expect(res.ok).toBe(false);
    }
    const nested = validateSandboxUiNode({
      kind: 'table',
      columns: [{ key: 'a', label: 'A' }],
      rows: [{ a: 'ok', innerHTML: '<script>alert(1)</script>' }],
    });
    expect(nested.ok).toBe(false);
  });

  it('enforces https-only URLs for links and images', () => {
    expect(
      validateSandboxUiNode({
        kind: 'link',
        label: 'bad',
        href: 'javascript:alert(1)',
      }).ok
    ).toBe(false);
    expect(
      validateSandboxUiNode({
        kind: 'image',
        src: 'http://example.com/a.png',
        alt: 'insecure',
      }).ok
    ).toBe(false);
    expect(
      validateSandboxUiNode({
        kind: 'image',
        src: 'data:image/svg+xml,<svg/>',
        alt: 'data',
      }).ok
    ).toBe(false);
  });

  it('enforces max depth and node budget limits', () => {
    let deep: SandboxUiNode = { kind: 'empty' };
    for (let i = 0; i <= SANDBOX_MAX_UI_DEPTH + 1; i += 1) {
      deep = { kind: 'stack', children: [deep] };
    }
    expect(validateSandboxUiNode(deep).ok).toBe(false);

    const wide = {
      kind: 'stack',
      children: Array.from({ length: SANDBOX_MAX_UI_NODES + 1 }, () => ({
        kind: 'empty',
      })),
    };
    expect(validateSandboxUiNode(wide).ok).toBe(false);
  });
});

describe('worker-guest outbound UI validation', () => {
  it('rejects invalid view nodes before posting them to the host', async () => {
    const channel = new MessageChannel();
    const responses: unknown[] = [];
    const guest = exposeWorkerExtension(
      {
        views: {
          badView: () =>
            ({
              kind: 'text',
              text: 'x',
              innerHTML: '<b>no</b>',
            }) as unknown as SandboxUiNode,
        },
      },
      { endpoint: channel.port2 as unknown as SandboxMessageEndpoint }
    );

    const onMessage = (event: MessageEvent<unknown>) => {
      responses.push(event.data);
    };
    channel.port1.addEventListener('message', onMessage);
    channel.port1.start();

    channel.port1.postMessage({
      channel: SANDBOX_CHANNEL,
      kind: 'init',
      requestId: 'r0',
      protocolVersion: SANDBOX_PROTOCOL_VERSION,
      packageId: 'ext.test',
      version: '0.1.0',
    });
    channel.port1.postMessage({
      channel: SANDBOX_CHANNEL,
      kind: 'activate',
      requestId: 'r1',
      context: {
        packageId: 'ext.test',
        version: '0.1.0',
        profileId: 'p1',
        installId: 'i1',
        locale: 'en',
        namespace: 'extTest',
      },
      declaredCapabilities: [],
      grantedCapabilities: [],
      declaredSettings: [],
      settings: {},
    });
    channel.port1.postMessage({
      channel: SANDBOX_CHANNEL,
      kind: 'renderSlotView',
      requestId: 'r2',
      handlerName: 'badView',
      view: { surface: 'panel' },
    });

    await new Promise((resolve) => setTimeout(resolve, 20));
    const renderResp = responses.find(
      (msg) =>
        typeof msg === 'object' &&
        msg !== null &&
        (msg as { requestId?: string }).requestId === 'r2'
    ) as { ok: boolean; error?: { code: string } } | undefined;

    expect(renderResp?.ok).toBe(false);
    expect(renderResp?.error?.code).toBe('invalid_input');

    channel.port1.removeEventListener('message', onMessage);
    guest.dispose();
    channel.port1.close();
  });
});
