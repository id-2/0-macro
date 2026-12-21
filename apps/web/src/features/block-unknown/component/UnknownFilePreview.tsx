import { ExclusiveSlot } from '@app/lib/extension-host/views/extension-slot';
import { lazyNamed } from '@core/util/lazyNamed';
import { useQuery } from '@tanstack/solid-query';
import { Match, Show, Suspense, Switch } from 'solid-js';
import {
  type TextPreviewFile,
  textPreviewQueryOptions,
} from '../queries/text-preview';
import { UnknownContent } from './UnknownContent';
import { UnknownSkeleton, UnknownTextSkeleton } from './UnknownSkeleton';

const UnknownTextContent = lazyNamed(
  () => import('./UnknownTextContent'),
  'UnknownTextContent'
);

function resolveDocumentType(
  file: TextPreviewFile | undefined,
  fileName: string
): string {
  const fromType = file?.fileType?.trim().toLowerCase();
  if (fromType && fromType !== 'unknown') {
    return fromType.replace(/[^a-z0-9-]+/g, '-').replace(/^-+|-+$/g, '');
  }
  const dot = fileName.lastIndexOf('.');
  if (dot >= 0 && dot < fileName.length - 1) {
    return fileName
      .slice(dot + 1)
      .trim()
      .toLowerCase()
      .replace(/[^a-z0-9-]+/g, '-')
      .replace(/^-+|-+$/g, '');
  }
  return 'unknown';
}

/**
 * Prop-driven unknown file body shared by the legacy block and Drive detail
 * hosts: text reads in place, anything else offers the file itself.
 */
export function UnknownFilePreview(props: {
  file: TextPreviewFile | undefined;
  fileName: string;
  convertingTo?: string;
  onShare: () => void;
  onDownload: () => void;
}) {
  const preview = useQuery(() => textPreviewQueryOptions(props.file));
  const text = () => (preview.isSuccess ? preview.data : null);
  const documentType = () => resolveDocumentType(props.file, props.fileName);

  const builtin = () => (
    <Switch
      fallback={
        <UnknownContent
          fileName={props.fileName}
          convertingTo={props.convertingTo}
          onShare={props.onShare}
          onDownload={props.onDownload}
        />
      }
    >
      <Match when={preview.isLoading}>
        <UnknownSkeleton />
      </Match>
      <Match when={text()}>
        {(value) => (
          <Suspense fallback={<UnknownTextSkeleton />}>
            <UnknownTextContent text={value()} />
          </Suspense>
        )}
      </Match>
    </Switch>
  );

  return (
    <Show when={props.file} fallback={builtin()}>
      {(file) => (
        <ExclusiveSlot
          slot="document-preview"
          qualifier={documentType() !== 'unknown' ? documentType() : undefined}
          props={{
            target: {
              type: 'document',
              id: file().documentId,
              title: props.fileName,
            },
            documentType: documentType() || 'unknown',
          }}
          builtin={builtin}
        />
      )}
    </Show>
  );
}
