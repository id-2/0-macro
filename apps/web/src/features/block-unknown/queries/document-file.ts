/**
 * The stored file of a document, as an extension `documentProvider` reads and
 * writes it. A write names the version it was based on and is refused when
 * the document was saved since, so it never overwrites that save.
 */

import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { fetchBinaryDocumentData } from '@queries/storage/binary-document';
import type {
  DocumentFileWrite,
  WritableDocumentFile,
} from '@rox-one/extension-sdk';
import { fetchBinary } from '@service-storage/util/fetchBinary';

const CONFLICT = 'VERSION_CONFLICT';

async function saveErrorHandler(response: Response) {
  if (response.status === 409) {
    const body = (await response.json().catch(() => null)) as {
      latestVersion?: unknown;
    } | null;
    if (typeof body?.latestVersion === 'number')
      return { code: CONFLICT, message: String(body.latestVersion) } as const;
  }
  return {
    code: 'HTTP_ERROR' as const,
    message: `HTTP error! status: ${response.status}`,
  };
}

export function documentFile(documentId: string): WritableDocumentFile {
  return {
    async read() {
      const data = await fetchBinaryDocumentData(documentId);
      if (data.isErr()) throw new Error('The document could not be loaded.');
      const bytes = await fetchBinary(data.value.blobUrl, 'arraybuffer');
      if (bytes.isErr())
        throw new Error('The document could not be downloaded.');
      return {
        bytes: bytes.value,
        version: data.value.documentMetadata.documentVersionId,
      };
    },
    async write(bytes, expectedVersion): Promise<DocumentFileWrite> {
      const result = await fetchWithToken<{ version: number }, typeof CONFLICT>(
        `${SERVER_HOSTS['document-storage-service']}/documents/${documentId}/file?expectedVersion=${expectedVersion}`,
        {
          method: 'PUT',
          headers: { 'Content-Type': 'application/octet-stream' },
          body: new Blob([bytes as BlobPart]),
          errorResponseHandler: saveErrorHandler,
          trace: { expectedStatusCodes: [409] },
        }
      );
      if (result.isOk()) return { saved: result.value.version };
      const conflict = result.error.find((e) => e.code === CONFLICT);
      if (conflict) return { conflict: Number(conflict.message) };
      throw new Error(
        result.error[0]?.message ?? 'The document could not be saved.'
      );
    },
  };
}
