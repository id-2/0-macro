// Previous release (0.1.0) web entry for `rox.ext-catalog-sources` rollback verification.
import {
  defineExtension,
  type ExtensionManifest,
} from '@macro-inc/extension-sdk';
import currentModule from '../index';
import previousManifest from './rox-extension.json';

export default defineExtension(
  previousManifest as unknown as ExtensionManifest,
  {
    handlers: currentModule.handlers,
    activate: currentModule.activate,
    deactivate: currentModule.deactivate,
    diagnose: currentModule.diagnose,
  }
);
