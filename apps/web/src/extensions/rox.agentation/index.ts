// Web module of `rox.agentation`.
import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
} from '@rox-one/extension-sdk';
import manifestJson from './rox-extension.json';
import { AgentationOverlay, AgentationPanel } from './views';

const manifest = manifestJson as unknown as ExtensionManifest;

export {
  type AnnotationReply,
  type AnnotationStatus,
  countPending,
  createAnnotationRecord,
  isSafeComponentPath,
  isSafeRoute,
  isSafeSelector,
  type UiAnnotation,
} from './model';
export { AgentationOverlay, AgentationPanel } from './views';

export default defineExtension(manifest, {
  handlers: {
    agentationOverlay: AgentationOverlay as Handler,
    agentationPanel: AgentationPanel as Handler,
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
