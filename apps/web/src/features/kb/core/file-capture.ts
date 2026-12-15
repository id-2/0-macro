import type { CaptureSource } from '@service-storage/generated/schemas/captureSource';
import type { CreateKbRecordCommand } from '@service-storage/generated/schemas/createKbRecordCommand';

const TEXT_EXTENSIONS = new Set(['md', 'markdown', 'txt']);
const HTML_EXTENSIONS = new Set(['html', 'htm']);
const EML_EXTENSIONS = new Set(['eml']);

export const MAX_KB_FILE_CAPTURE_BYTES = 10 * 1024 * 1024;

function normalizeExtension(fileName: string): string {
  const dot = fileName.lastIndexOf('.');
  if (dot <= 0 || dot === fileName.length - 1) return 'bin';
  const ext = fileName.slice(dot + 1).toLowerCase();
  if (ext === 'markdown') return 'md';
  if (ext === 'htm') return 'html';
  return ext;
}

function encodeBytesBase64(bytes: Uint8Array): string {
  let binary = '';
  const chunkSize = 0x8000;
  for (let i = 0; i < bytes.length; i += chunkSize) {
    const slice = bytes.subarray(i, i + chunkSize);
    binary += String.fromCharCode(...slice);
  }
  return btoa(binary);
}

async function readFileBytes(file: File): Promise<Uint8Array> {
  if (typeof file.arrayBuffer === 'function') {
    return new Uint8Array(await file.arrayBuffer());
  }
  return await new Promise<Uint8Array>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      if (reader.result instanceof ArrayBuffer) {
        resolve(new Uint8Array(reader.result));
      } else {
        reject(new Error('Expected ArrayBuffer from FileReader'));
      }
    };
    reader.onerror = () =>
      reject(reader.error ?? new Error('Failed reading file bytes'));
    reader.readAsArrayBuffer(file);
  });
}

/**
 * Convert a browser `File` into a `CreateKbRecordCommand` for `/kb/v1/records`.
 * Text/HTML/EML files preserve UTF-8 fields alongside binary base64 where needed.
 */
export async function fileToCreateKbRecordCommand(
  file: File,
  options: {
    databaseId?: string;
    groupId?: string;
    captureSource?: CaptureSource;
    tags?: string[];
  } = {}
): Promise<CreateKbRecordCommand> {
  if (file.size > MAX_KB_FILE_CAPTURE_BYTES) {
    throw new Error(
      `KB file "${file.name}" exceeds the ${Math.floor(MAX_KB_FILE_CAPTURE_BYTES / (1024 * 1024))} MiB upload limit`
    );
  }
  const ext = normalizeExtension(file.name);
  const bytes = await readFileBytes(file);
  if (bytes.byteLength > MAX_KB_FILE_CAPTURE_BYTES) {
    throw new Error(
      `KB file "${file.name}" exceeds the ${Math.floor(MAX_KB_FILE_CAPTURE_BYTES / (1024 * 1024))} MiB upload limit`
    );
  }

  const base: CreateKbRecordCommand = {
    title: file.name,
    fileName: file.name,
    fileType: ext,
    captureSource: options.captureSource ?? 'upload',
    databaseId: options.databaseId ?? null,
    groupId: options.groupId ?? null,
    tags: options.tags ?? [],
  };

  function assertUtf8WithinLimit(text: string, fileName: string): string {
    if (new TextEncoder().encode(text).byteLength > MAX_KB_FILE_CAPTURE_BYTES) {
      throw new Error(
        `KB file "${fileName}" exceeds the ${Math.floor(MAX_KB_FILE_CAPTURE_BYTES / (1024 * 1024))} MiB upload limit`
      );
    }
    return text;
  }

  if (EML_EXTENSIONS.has(ext)) {
    const rawEml = assertUtf8WithinLimit(
      new TextDecoder().decode(bytes),
      file.name
    );
    return {
      ...base,
      captureSource: options.captureSource ?? 'mail_forward',
      rawEml,
    };
  }

  if (HTML_EXTENSIONS.has(ext)) {
    const html = assertUtf8WithinLimit(
      new TextDecoder().decode(bytes),
      file.name
    );
    return {
      ...base,
      html,
    };
  }

  if (TEXT_EXTENSIONS.has(ext)) {
    const content = assertUtf8WithinLimit(
      new TextDecoder().decode(bytes),
      file.name
    );
    return {
      ...base,
      content,
    };
  }

  return {
    ...base,
    contentBase64: encodeBytesBase64(bytes),
  };
}

/** Split a comma-separated list into trimmed non-empty strings. */
export function parseCommaList(raw: string): string[] {
  return raw
    .split(',')
    .map((part) => part.trim())
    .filter((part) => part.length > 0);
}
