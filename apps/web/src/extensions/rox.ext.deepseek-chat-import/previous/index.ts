// Previous release (0.1.0) web entry of `rox.ext.deepseek-chat-import`.

import {
  defineExtension,
  type ExtensionManifest,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { diagnoseImport } from '../model';
import { ImportDialogPanel, ImportSettingsPage } from '../views';
import manifest from './rox-extension.json';

async function openImportCommand(host: Host): Promise<void> {
  await host.ui.open('import-dialog');
}

async function sidebarImportAction(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  await host.ui.open('import-dialog', objects[0]);
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    openImportCommand,
    sidebarImportAction,
    importDialogPanel: ImportDialogPanel,
    importSettingsPage: ImportSettingsPage,
  },
  diagnose: diagnoseImport,
});
