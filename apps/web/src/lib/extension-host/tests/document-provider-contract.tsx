/**
 * The contract every bundled `documentProvider` keeps, run against the real
 * package (its generated manifest and entry) in a real host: it opens the
 * file types it declares, saves on top of the version it read and never over
 * a newer one, previews without `documents.write`, and gives the document
 * back to the built-in view when the package is turned off. Each provider's
 * test calls `describeDocumentProviderContract` with how to see and edit its
 * fixture.
 */

import type {
  DocumentFileWrite,
  WritableDocumentFile,
} from '@rox-one/extension-sdk';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import { createRoot } from 'solid-js';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { ExtensionHostContextProvider } from '../context/extension-host-context';
import type { EnabledPackage } from '../core/types';
import { EXTENSION_ENTRIES } from '../entries.generated';
import { HOTKEY_COMMAND_SINK } from '../hotkey-command-sink';
import { EXTENSION_MANIFESTS } from '../manifests.generated';
import { createExtensionHost, type ExtensionHost } from '../primitives/host';
import { DocumentProviderHost } from '../views/document-provider';
import { createFakeEnablement, profileSet } from './control-package';

export type DocumentProviderContract = {
  packageId: string;
  /** The stored file the provider opens: one of its declared file types. */
  fixture: { fileType: string; text: string };
  /** Resolves once the provider shows the fixture named `name`. */
  opened: (name: string) => Promise<void>;
  /** Changes the open document as a person does, so it has unsaved changes. */
  edit: (name: string) => Promise<void>;
  /** Text the saved file holds after `edit`. */
  edited: string;
};

const DOCUMENT_ID = 'doc-contract';
const NAME = 'Contract fixture';

export function describeDocumentProviderContract(
  contract: DocumentProviderContract
) {
  const manifest = EXTENSION_MANIFESTS.find((m) => m.id === contract.packageId);
  const namespace = manifest?.locales?.namespace;
  const message = (key: string) => `${namespace}.${key}`;
  const permissions = manifest?.permissions ?? [];
  /** Every permission the package declares, or only the required ones. */
  const writer = permissions.map((p) => p.capability);
  const reader = permissions
    .filter((p) => !p.optional)
    .map((p) => p.capability);
  const disposers: (() => void)[] = [];

  // A cold test import of a package and its editor can take longer than the
  // host's activation cap; the app loads a built chunk.
  beforeAll(async () => {
    await EXTENSION_ENTRIES.find(
      (e) => e.id === contract.packageId && e.version === manifest?.version
    )?.load({ signal: new AbortController().signal });
  }, 120_000);

  afterEach(() => {
    cleanup();
    for (const dispose of disposers.splice(0)) dispose();
  });

  const enabled = (grants: readonly string[]): EnabledPackage => ({
    id: contract.packageId,
    version: manifest?.version ?? '',
    installId: `install-${contract.packageId}`,
    grantedCapabilities: grants as EnabledPackage['grantedCapabilities'],
  });

  async function hostWith(grants: readonly string[]) {
    const enablement = createFakeEnablement(
      profileSet('profile-a', [enabled(grants)])
    );
    const host = createRoot((dispose) => {
      disposers.push(dispose);
      return createExtensionHost({
        enablement: enablement.source,
        entries: EXTENSION_ENTRIES,
        manifests: EXTENSION_MANIFESTS,
        platform: 'web',
        commands: HOTKEY_COMMAND_SINK,
        translate: (ns, key) => `${ns}.${key}`,
      });
    });
    await waitFor(() =>
      expect(
        host.documentProviderFor(contract.fixture.fileType)?.row.packageId
      ).toBe(contract.packageId)
    );
    return { host, enablement };
  }

  function fileAt(version: number) {
    const read = vi.fn(async () => ({
      bytes: new TextEncoder().encode(contract.fixture.text)
        .buffer as ArrayBuffer,
      version,
    }));
    const write =
      vi.fn<(bytes: Uint8Array, v: number) => Promise<DocumentFileWrite>>();
    const file: WritableDocumentFile = { read, write };
    return { file, read, write };
  }

  /** Renders the document host; resolves once the package's code replaced the built-in view. */
  async function open(
    host: ExtensionHost,
    file: WritableDocumentFile,
    canEdit = true
  ) {
    const view = render(() => (
      <ExtensionHostContextProvider host={host}>
        <DocumentProviderHost
          documentId={DOCUMENT_ID}
          name={NAME}
          fileType={contract.fixture.fileType}
          canEdit={canEdit}
          file={file}
          builtin={() => <p data-testid="builtin-view">builtin</p>}
        />
      </ExtensionHostContextProvider>
    ));
    // The first activation imports the package module and its editor.
    await waitFor(
      () => expect(screen.queryByTestId('builtin-view')).toBeNull(),
      { timeout: 15_000 }
    );
    return view;
  }

  const saveButton = () =>
    screen.getByRole('button', { name: message('action_save') });

  describe(`document provider contract: ${contract.packageId}`, {
    timeout: 30_000,
  }, () => {
    it('is a bundled package with a documentProvider for the fixture type', () => {
      const provider = manifest?.contributions?.find(
        (c) => c.kind === 'documentProvider'
      );
      expect(provider).toBeDefined();
      expect(
        provider?.kind === 'documentProvider' &&
          provider.formats.map((f) => f.fileType)
      ).toContain(contract.fixture.fileType);
    });

    it('opens a document of its format in the provider, not the built-in view', async () => {
      const { host } = await hostWith(writer);
      const { file, read } = fileAt(7);
      const view = await open(host, file);
      await contract.opened(NAME);
      expect(read).toHaveBeenCalled();
      expect(
        view.container.querySelector(
          `[data-document-provider="${contract.packageId}"]`
        )
      ).not.toBeNull();
      expect(screen.queryByTestId('builtin-view')).toBeNull();
      // Opening is not an edit: there is nothing to save.
      expect(saveButton()).toHaveProperty('disabled', true);
    });

    it('saves on top of the version it read and never over a newer save', async () => {
      const { host } = await hostWith(writer);
      const { file, write } = fileAt(7);
      write
        .mockResolvedValueOnce({ saved: 8 })
        .mockResolvedValueOnce({ conflict: 9 });
      await open(host, file);
      await contract.opened(NAME);

      await contract.edit(NAME);
      fireEvent.click(saveButton());
      await screen.findByText(message('status_saved'));
      expect(write).toHaveBeenCalledTimes(1);
      const [bytes, expected] = write.mock.calls[0]!;
      expect(expected).toBe(7);
      expect(new TextDecoder().decode(bytes)).toContain(contract.edited);

      // The next save is based on the version the first one stored.
      await contract.edit(NAME);
      fireEvent.click(saveButton());
      await screen.findByText(message('status_conflict'));
      expect(write).toHaveBeenCalledTimes(2);
      expect(write.mock.calls[1]![1]).toBe(8);
      expect(
        screen.getByRole('button', { name: message('action_reload') })
      ).toBeTruthy();
    });

    it('keeps the open editor and its unsaved draft when another provider is turned on', async () => {
      const { host, enablement } = await hostWith(writer);
      const { file, read } = fileAt(7);
      await open(host, file);
      await contract.opened(NAME);
      await contract.edit(NAME);

      const other = EXTENSION_MANIFESTS.find(
        (m) =>
          m.id !== contract.packageId &&
          m.contributions?.some((c) => c.kind === 'documentProvider')
      )!;
      enablement.setEffectiveSet(
        profileSet('profile-a', [
          enabled(writer),
          { ...enabled([]), id: other.id, version: other.version },
        ])
      );
      await waitFor(() => expect(host.health(other.id)).toBeDefined());

      expect(read).toHaveBeenCalledTimes(1);
      expect(saveButton()).toHaveProperty('disabled', false);
    });

    it('previews without documents.write: no save', async () => {
      expect(reader).not.toContain('documents.write');
      const { host } = await hostWith(reader);
      const { file, write } = fileAt(7);
      await open(host, file);
      await contract.opened(NAME);
      expect(
        screen.queryByRole('button', { name: message('action_save') })
      ).toBeNull();
      expect(write).not.toHaveBeenCalled();
    });

    it('gives the document back to the built-in view when the package is turned off', async () => {
      const { host, enablement } = await hostWith(writer);
      const { file } = fileAt(7);
      await open(host, file);
      await contract.opened(NAME);

      enablement.setEffectiveSet(profileSet('profile-a', []));
      await screen.findByTestId('builtin-view');
      expect(
        host.documentProviderFor(contract.fixture.fileType)
      ).toBeUndefined();
    });
  });
}
