// Client-side format router, read-only gate, and resource tracker for `rox.office-readonly` (D23).
import type { Host } from '@macro-inc/extension-sdk';

export type OfficeFormat = 'docx' | 'xlsx' | 'pptx';
export type ViewerPlatform = 'web' | 'desktop' | 'ios' | 'android';
export type FallbackMode = 'pdf' | 'download';
export type RenderStrategy =
  | 'rox-docx-readonly'
  | 'rox-xlsx-readonly'
  | 'rox-pptx-readonly'
  | 'fallback-pdf'
  | 'fallback-download';

export interface OfficePreviewState {
  readonly documentId: string;
  readonly filename: string;
  readonly format: OfficeFormat;
  readonly canEdit: false;
  readonly syncSessionEnabled: false;
  readonly strategy: RenderStrategy;
  readonly fallbackReason: string | null;
  readonly sourceSha256: string;
}

export function detectFormatFromName(filename: string): OfficeFormat | null {
  const lower = filename.trim().toLowerCase();
  if (lower.endsWith('.docx')) return 'docx';
  if (lower.endsWith('.xlsx')) return 'xlsx';
  if (lower.endsWith('.pptx')) return 'pptx';
  return null;
}

export function resolveRenderStrategy(
  format: OfficeFormat,
  platform: ViewerPlatform,
  fallback: FallbackMode,
  engineFailed = false
): { strategy: RenderStrategy; fallbackReason: string | null } {
  const supported = platform === 'web' || platform === 'desktop';
  if (!supported || engineFailed) {
    return {
      strategy: fallback === 'pdf' ? 'fallback-pdf' : 'fallback-download',
      fallbackReason: !supported
        ? 'error_unsupported_platform'
        : 'error_render_failed',
    };
  }
  const strategy: RenderStrategy =
    format === 'docx'
      ? 'rox-docx-readonly'
      : format === 'xlsx'
        ? 'rox-xlsx-readonly'
        : 'rox-pptx-readonly';
  return { strategy, fallbackReason: null };
}

export class ReadonlyViewerRegistry {
  private readonly openTabs = new Map<
    string,
    { objectUrl?: string; terminateWorker?: () => void }
  >();
  private revokedUrls: string[] = [];

  registerTab(
    documentId: string,
    handle: { objectUrl?: string; terminateWorker?: () => void }
  ): void {
    this.openTabs.set(documentId, handle);
  }

  openCount(): number {
    return this.openTabs.size;
  }

  revokedUrlCount(): number {
    return this.revokedUrls.length;
  }

  closeAll(revokeObjectUrl: (url: string) => void = () => {}): number {
    const count = this.openTabs.size;
    for (const handle of this.openTabs.values()) {
      handle.terminateWorker?.();
      if (handle.objectUrl) {
        revokeObjectUrl(handle.objectUrl);
        this.revokedUrls.push(handle.objectUrl);
      }
    }
    this.openTabs.clear();
    return count;
  }
}

export async function loadPreviewState(
  host: Host,
  documentId: string
): Promise<OfficePreviewState | undefined> {
  const stored = await host.storage.get<OfficePreviewState>(
    `office/last/${documentId}`
  );
  return stored?.value;
}

export async function deleteOfficeReadonlyData(host: Host): Promise<number> {
  const keys = await host.storage.list({ prefix: 'office/' });
  for (const key of keys) await host.storage.delete(key);
  return keys.length;
}
