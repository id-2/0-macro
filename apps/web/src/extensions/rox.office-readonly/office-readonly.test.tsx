// Web tests for `rox.office-readonly` (D23): acceptance success, negative, cleanup.
import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import { createTestHost, fixtureRef } from '@macro-inc/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import module, { activeListenerCount, viewerRegistry } from './index';
import {
  deleteOfficeReadonlyData,
  detectFormatFromName,
  type OfficePreviewState,
  resolveRenderStrategy,
} from './model';
import previousModule from './previous/index';
import previousRawManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { OfficeViewerPanel } from './views';

const manifest = rawManifest as unknown as ExtensionManifest;
const webManifest: ExtensionManifest = {
  ...manifest,
  contributions: manifest.contributions.filter((c) => c.kind !== 'agentTool'),
};

function makeFakeHost(
  previews: OfficePreviewState[],
  granted = true
): Host & { store: Map<string, OfficePreviewState> } {
  const store = new Map<string, OfficePreviewState>();
  for (const p of previews) store.set(`office/last/${p.documentId}`, p);
  return {
    store,
    context: {
      packageId: 'rox.office-readonly',
      version: '0.1.1',
      profileId: 'p1',
      installId: 'i1',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      openBeside: async () => {},
      toast: () => {},
      t: (k, vals) => (vals ? `${k}:${Object.values(vals).join(',')}` : k),
    },
    data: {} as Host['data'],
    storage: {
      get: async <T,>(k: string) =>
        store.has(k)
          ? { value: store.get(k) as unknown as T, revision: 1 }
          : undefined,
      set: async (k, v) => {
        store.set(k, v as OfficePreviewState);
        return { revision: 2 };
      },
      delete: async (k) => {
        store.delete(k);
      },
      list: async ({ prefix = '' } = {}) =>
        [...store.keys()].filter((k) => k.startsWith(prefix)),
    },
    permissions: { has: () => granted, onChange: () => () => {} },
    settings: {
      get: () => 'pdf' as never,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('rox.office-readonly web', () => {
  it('success: opens DOCX, XLSX, PPTX read-only with canEdit=false, sync=none, and intact SHA-256', async () => {
    const samples: OfficePreviewState[] = [
      {
        documentId: 'doc-1',
        filename: 'sample.docx',
        format: 'docx',
        canEdit: false,
        syncSessionEnabled: false,
        strategy: 'rox-docx-readonly',
        fallbackReason: null,
        sourceSha256: 'sha256:aaaa',
      },
      {
        documentId: 'doc-2',
        filename: 'sample.xlsx',
        format: 'xlsx',
        canEdit: false,
        syncSessionEnabled: false,
        strategy: 'rox-xlsx-readonly',
        fallbackReason: null,
        sourceSha256: 'sha256:bbbb',
      },
      {
        documentId: 'doc-3',
        filename: 'sample.pptx',
        format: 'pptx',
        canEdit: false,
        syncSessionEnabled: false,
        strategy: 'rox-pptx-readonly',
        fallbackReason: null,
        sourceSha256: 'sha256:cccc',
      },
    ];
    const host = makeFakeHost(samples);
    for (const s of samples) {
      const view = render(() =>
        OfficeViewerPanel({
          host,
          target: { type: 'document', id: s.documentId, title: s.filename },
        })
      );
      expect(await view.findByTestId('office-filename')).toBeTruthy();
      expect(
        view.getByTestId('office-readonly-viewer').getAttribute('data-can-edit')
      ).toBe('false');
      expect(
        view
          .getByTestId('office-readonly-viewer')
          .getAttribute('data-sync-session')
      ).toBe('none');
      expect(view.getByTestId('office-strategy').textContent).toBe(s.strategy);
      expect(view.getByTestId('office-hash').textContent).toContain(
        s.sourceSha256
      );
      view.unmount();
    }
  });

  it('negative: unsupported platform uses fallback mode; rejects non-Office formats; diagnose catches missing permission', async () => {
    expect(detectFormatFromName('script.exe')).toBeNull();
    const mobile = resolveRenderStrategy('docx', 'ios', 'pdf');
    expect(mobile).toEqual({
      strategy: 'fallback-pdf',
      fallbackReason: 'error_unsupported_platform',
    });

    const fallbackSample: OfficePreviewState = {
      documentId: 'doc-ios',
      filename: 'sample.docx',
      format: 'docx',
      canEdit: false,
      syncSessionEnabled: false,
      strategy: 'fallback-pdf',
      fallbackReason: 'error_unsupported_platform',
      sourceSha256: 'sha256:aaaa',
    };
    const host = makeFakeHost([fallbackSample]);
    const view = render(() =>
      OfficeViewerPanel({
        host,
        target: { type: 'document', id: 'doc-ios', title: 'sample.docx' },
      })
    );
    expect(await view.findByTestId('office-fallback-banner')).toBeTruthy();
    view.unmount();

    const noPermHost = makeFakeHost([], false);
    const diag = await module.diagnose?.(noPermHost);
    expect(diag?.some((d) => d.code === 'missing_read_permission')).toBe(true);
  });

  it('cleanup: disable closes open tabs, terminates workers, leaves 0 registrations; delete-data clears metadata; 0.1.0 loads', async () => {
    let workersTerminated = 0;
    const th = createTestHost({
      manifest: webManifest,
      module,
      granted: ['documents.read', 'files.read'],
    });
    await th.activate();
    expect(activeListenerCount()).toBe(1);
    viewerRegistry.registerTab('doc-1', {
      objectUrl: 'blob:test-1',
      terminateWorker: () => {
        workersTerminated += 1;
      },
    });
    await th.runObjectAction('open-readonly', [fixtureRef('document')]);
    expect(viewerRegistry.openCount()).toBe(2);

    await th.deactivate();
    expect(viewerRegistry.openCount()).toBe(0);
    expect(workersTerminated).toBe(1);
    expect(activeListenerCount()).toBe(0);
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);

    const fake = makeFakeHost([
      {
        documentId: 'doc-1',
        filename: 'sample.docx',
        format: 'docx',
        canEdit: false,
        syncSessionEnabled: false,
        strategy: 'rox-docx-readonly',
        fallbackReason: null,
        sourceSha256: 'sha256:aaaa',
      },
    ]);
    expect(await deleteOfficeReadonlyData(fake)).toBe(1);
    expect(fake.store.size).toBe(0);
    expect((previousRawManifest as { version: string }).version).toBe('0.1.0');
    expect(previousModule.handlers).toBeDefined();
  });
});
