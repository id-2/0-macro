import { t } from '@app/lib/i18n';
import type {
  DocumentProviderProps,
  Host,
  WritableDocumentFile,
} from '@rox-one/extension-sdk';
import {
  type Component,
  createMemo,
  createResource,
  type JSX,
  Show,
} from 'solid-js';
import { Dynamic } from 'solid-js/web';
import { ExtensionBoundary } from '../components/extension-boundary';
import { useOptionalExtensionHost } from '../context/extension-host-context';
import type { DocumentProviderMatch, ExtensionHost } from '../primitives/host';

type OpenProvider = DocumentProviderMatch & {
  mode: DocumentProviderProps['mode'];
};

/**
 * The lookup returns a new object whenever the enabled packages or the
 * document's metadata change. Only a real change may remount the provider: a
 * remount drops the person's unsaved draft.
 */
function sameProvider(
  a: OpenProvider | undefined,
  b: OpenProvider | undefined
): boolean {
  return (
    a?.row === b?.row &&
    a?.format === b?.format &&
    a?.canWrite === b?.canWrite &&
    a?.mode === b?.mode
  );
}

type DocumentHostProps = {
  documentId: string;
  name: string;
  fileType: string | undefined;
  /** The person may edit the document. */
  canEdit: boolean;
  file: WritableDocumentFile;
  /** The built-in view: no provider, pending enablement, or a throw. */
  builtin: () => JSX.Element;
};

/**
 * The document host: the `documentProvider` declaring the document's file
 * type shows it, in `edit` mode only when the person may edit it, the package
 * holds `documents.write` and the provider declares `edit`. Otherwise the
 * built-in view shows.
 */
export function DocumentProviderHost(props: DocumentHostProps) {
  const host = useOptionalExtensionHost();
  const match = createMemo(
    (open: OpenProvider | undefined): OpenProvider | undefined => {
      if (!host || !props.fileType) return;
      const found = host.documentProviderFor(props.fileType);
      if (!found) return;
      // A change to any package makes enablement pending for a moment. Nothing
      // opens meanwhile, but a provider that is still enabled stays open.
      if (host.enablementPending?.() && found.row !== open?.row) return;
      const capabilities = found.row.contribution.capabilities;
      const mode: DocumentProviderProps['mode'] =
        props.canEdit && found.canWrite && capabilities.includes('edit')
          ? 'edit'
          : 'preview';
      if (mode === 'preview' && !capabilities.includes('preview')) return;
      return { ...found, mode };
    },
    undefined,
    { equals: sameProvider }
  );
  return (
    <Show when={host && match()} keyed fallback={props.builtin()}>
      {(found) => (
        <ProviderContribution
          host={host as ExtensionHost}
          found={found}
          {...props}
        />
      )}
    </Show>
  );
}

function ProviderContribution(
  props: DocumentHostProps & {
    host: ExtensionHost;
    found: OpenProvider;
  }
) {
  const key = () => props.found.row.key;
  const [component] = createResource(key, (k) =>
    props.host.loadComponent<Record<string, unknown>>(k)
  );
  // The package host exists once the package is active.
  const ready = () => {
    const loaded = component();
    const host = props.host.packageHost(props.found.row.packageId);
    return loaded && host
      ? {
          component: loaded as unknown as Component<DocumentProviderProps>,
          host,
        }
      : undefined;
  };
  const providerProps = (host: Host): DocumentProviderProps => {
    const base = {
      host,
      target: { type: 'document', id: props.documentId, title: props.name },
      name: props.name,
      format: props.found.format,
      capabilities: props.found.row.contribution.capabilities,
    } as const;
    // A preview handle has no `write`, so a provider cannot save by accident.
    // Every write rechecks the live grant, so a revoked documents.write stops it.
    const file: WritableDocumentFile = {
      read: () => props.file.read(),
      write: (bytes, expectedVersion) => {
        if (
          props.fileType === undefined ||
          !props.host.documentProviderFor(props.fileType)?.canWrite
        )
          return Promise.reject(new Error('documents.write is not granted'));
        return props.file.write(bytes, expectedVersion);
      },
    };
    return props.found.mode === 'edit'
      ? { ...base, mode: 'edit', file }
      : { ...base, mode: 'preview', file: { read: () => props.file.read() } };
  };
  return (
    <div
      class="size-full"
      data-document-provider={props.found.row.packageId}
      style={{ display: 'contents' }}
    >
      <ExtensionBoundary
        name={props.found.row.packageId}
        failedLabel={t('extensionHost.failed')}
        onError={(error) => props.host.slots.reportSlotError(key(), error)}
        fallback={props.builtin()}
        builtin={props.builtin}
      >
        <Show when={ready()} fallback={props.builtin()}>
          {(loaded) => (
            <Dynamic
              component={loaded().component}
              {...providerProps(loaded().host)}
            />
          )}
        </Show>
      </ExtensionBoundary>
    </div>
  );
}
