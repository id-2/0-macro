import {
  defineExtension,
  type ExtensionManifest,
  type Host,
  type SlotHandler,
} from '@rox-one/extension-sdk';
import manifestJson from './rox-extension.json';
import { ParquetPreviewSlot, ParquetViewerPanel } from './views';

const manifest = manifestJson as unknown as ExtensionManifest;
const disposers = new Set<() => void>();

export function activeListenerCount(): number {
  return disposers.size;
}

export default defineExtension(manifest, {
  handlers: {
    parquetPreviewSlot: ParquetPreviewSlot as SlotHandler,
    parquetViewerPanel: ParquetViewerPanel,
  },
  activate(host: Host) {
    const dispose = host.permissions.onChange(() => {
      host.log.info('parquet_viewer_permissions_changed');
    });
    disposers.add(dispose);
  },
  deactivate() {
    for (const dispose of disposers) dispose();
    disposers.clear();
  },
  async diagnose(host: Host) {
    if (!host.permissions.has('documents.read')) {
      return [
        {
          code: 'missing_documents_read',
          messageKey: 'diag_missing_permission',
        },
      ];
    }
    return [];
  },
});
