// Web module entry for `rox.automation-groups`.

import {
  defineExtension,
  type ExtensionManifest,
} from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import { AutomationGroupsPanel } from './views';

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    groupsPanel: AutomationGroupsPanel,
  },
  activate() {},
  deactivate() {},
});
