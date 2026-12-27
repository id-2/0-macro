// Web module of `rox.animation`.
import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
} from '@rox-one/extension-sdk';
import manifestJson from './rox-extension.json';
import { AnimationStudioPanel, SceneDirectiveView } from './views';

const manifest = manifestJson as unknown as ExtensionManifest;

export {
  clampSceneHeight,
  DEFAULT_SCENE_DOCUMENT,
  DEFAULT_SCENE_JSON,
  escapeHtml,
  escapeJsonForScript,
  exportSceneHtml,
  type SceneDocument,
  type SceneEdge,
  type SceneNode,
  type SceneStep,
  type SceneValidationResult,
  validateSceneJson,
  validateScenePath,
} from './model';
export { AnimationStudioPanel, SceneDirectiveView } from './views';

export default defineExtension(manifest, {
  handlers: {
    renderSceneDirective: SceneDirectiveView as Handler,
    animationStudioPanel: AnimationStudioPanel as Handler,
  },
  async diagnose(host) {
    if (!host.permissions.has('messages.read')) {
      return [
        {
          code: 'missing_messages_read',
          messageKey: 'diag_missing_messages_read',
        },
      ];
    }
    return [];
  },
});
