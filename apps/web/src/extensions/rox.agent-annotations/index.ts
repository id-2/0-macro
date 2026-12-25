// Web module of `rox.agent-annotations`.
import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
} from '@rox-one/extension-sdk';
import manifestJson from './rox-extension.json';
import { AnnotationsPanel, AnnotationsToolbar } from './views';

const manifest = manifestJson as unknown as ExtensionManifest;

export {
  type AnnotationSeverity,
  createPinRecord,
  type ElementAnnotationPin,
  filterPins,
  isSafePageUrl,
  isValidCssSelector,
  type PinStatus,
} from './model';
export { AnnotationsPanel, AnnotationsToolbar } from './views';

export default defineExtension(manifest, {
  handlers: {
    annotationsToolbar: AnnotationsToolbar as Handler,
    annotationsPanel: AnnotationsPanel as Handler,
  },
  async diagnose(host) {
    if (!host.permissions.has('sessions.read')) {
      return [
        {
          code: 'missing_sessions_read',
          messageKey: 'diag_missing_sessions_read',
        },
      ];
    }
    return [];
  },
});
