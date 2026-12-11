// Web module of `rox.ext.deepseek-chat-import` v0.1.1 (D19).
// Adapted from @deepseek-ai/dsh-deepseek-chat-import (MIT); notices in
// extensions/rox.ext.deepseek-chat-import/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { diagnoseImport } from './model';
import manifest from './rox-extension.json';
import { ImportDialogPanel, ImportSettingsPage } from './views';

let activeController: AbortController | undefined;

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
  activate() {
    activeController = new AbortController();
  },
  deactivate() {
    activeController?.abort();
    activeController = undefined;
  },
  diagnose: diagnoseImport,
});
