import type { WritableDocumentFile } from '@rox-one/extension-sdk';

/**
 * `file`, reporting the text it last read or stored. The code block shows,
 * downloads and autosaves its own copy of the text without a version check,
 * so a copy older than what a document provider saved would overwrite it.
 */
export function reportingText(
  file: WritableDocumentFile,
  onText: (text: string) => void
): WritableDocumentFile {
  const report = (bytes: ArrayBuffer | Uint8Array) =>
    onText(new TextDecoder().decode(bytes));
  return {
    async read() {
      const stored = await file.read();
      report(stored.bytes);
      return stored;
    },
    async write(bytes, expectedVersion) {
      const result = await file.write(bytes, expectedVersion);
      if ('saved' in result) report(bytes);
      return result;
    },
  };
}
