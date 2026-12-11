// Pre-flight ZIP central-directory & zip-slip guard for `rox.ext.deepseek-chat-import` (D19).
// Rejects oversized archives, unsafe paths (`../`, leading `/`, drive letters, symlinks),
// and duplicate entries BEFORE inflating any byte.

export interface ZipGuardLimits {
  readonly maxUploadBytes: number;
  readonly maxEntryBytes: number;
  readonly maxZipEntries: number;
}

export type ZipGuardErrorCode =
  | 'deepseek-import/too-large'
  | 'deepseek-import/unsafe-path'
  | 'deepseek-import/duplicate-entry'
  | 'deepseek-import/unreadable-archive';

export type ZipGuardResult =
  | { readonly ok: true; readonly entryNames: readonly string[] }
  | { readonly ok: false; readonly code: ZipGuardErrorCode };

const EOCD_SIG = 0x06054b50;
const CDH_SIG = 0x02014b50;
const DRIVE_RE = /^[A-Za-z]:/;

export function isSafeZipPath(raw: string): boolean {
  if (!raw || raw.includes('\0')) return false;
  if (raw.startsWith('/') || raw.startsWith('\\')) return false;
  if (DRIVE_RE.test(raw)) return false;
  for (const segment of raw.split(/[/\\]/)) {
    if (segment === '..' || segment === '.') return false;
  }
  return true;
}

export function inspectZipCentralDirectory(
  bytes: Uint8Array,
  limits: ZipGuardLimits
): ZipGuardResult {
  if (bytes.byteLength > limits.maxUploadBytes) {
    return { ok: false, code: 'deepseek-import/too-large' };
  }
  if (bytes.byteLength < 22) {
    return { ok: false, code: 'deepseek-import/unreadable-archive' };
  }

  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const minPos = Math.max(0, bytes.byteLength - 22 - 65535);
  let eocdPos = -1;
  for (let pos = bytes.byteLength - 22; pos >= minPos; pos -= 1) {
    if (view.getUint32(pos, true) === EOCD_SIG) {
      const commentLen = view.getUint16(pos + 20, true);
      if (pos + 22 + commentLen === bytes.byteLength) {
        eocdPos = pos;
        break;
      }
    }
  }
  if (eocdPos < 0)
    return { ok: false, code: 'deepseek-import/unreadable-archive' };

  const entryCount = view.getUint16(eocdPos + 10, true);
  const cdSize = view.getUint32(eocdPos + 12, true);
  const cdOffset = view.getUint32(eocdPos + 16, true);
  if (entryCount > limits.maxZipEntries) {
    return { ok: false, code: 'deepseek-import/too-large' };
  }
  if (cdOffset + cdSize > eocdPos || cdOffset + cdSize > bytes.byteLength) {
    return { ok: false, code: 'deepseek-import/unreadable-archive' };
  }

  const decoder = new TextDecoder('utf-8', { fatal: true });
  const seen = new Set<string>();
  const names: string[] = [];
  let cursor = cdOffset;

  for (let i = 0; i < entryCount; i += 1) {
    if (
      cursor + 46 > cdOffset + cdSize ||
      view.getUint32(cursor, true) !== CDH_SIG
    ) {
      return { ok: false, code: 'deepseek-import/unreadable-archive' };
    }
    const uncompressedSize = view.getUint32(cursor + 24, true);
    const nameLen = view.getUint16(cursor + 28, true);
    const extraLen = view.getUint16(cursor + 30, true);
    const commentLen = view.getUint16(cursor + 32, true);
    const externalAttrs = view.getUint32(cursor + 38, true);

    const nameEnd = cursor + 46 + nameLen;
    const nextCursor = nameEnd + extraLen + commentLen;
    if (nextCursor > cdOffset + cdSize) {
      return { ok: false, code: 'deepseek-import/unreadable-archive' };
    }

    const unixMode = (externalAttrs >>> 16) & 0o170000;
    if (unixMode === 0o120000) {
      return { ok: false, code: 'deepseek-import/unsafe-path' };
    }

    let name: string;
    try {
      name = decoder.decode(bytes.subarray(cursor + 46, nameEnd));
    } catch {
      return { ok: false, code: 'deepseek-import/unreadable-archive' };
    }
    if (!isSafeZipPath(name)) {
      return { ok: false, code: 'deepseek-import/unsafe-path' };
    }
    const normalized = name.replace(/\\/g, '/');
    if (seen.has(normalized)) {
      return { ok: false, code: 'deepseek-import/duplicate-entry' };
    }
    seen.add(normalized);
    if (uncompressedSize > limits.maxEntryBytes) {
      return { ok: false, code: 'deepseek-import/too-large' };
    }
    if (!normalized.endsWith('/')) names.push(normalized);
    cursor = nextCursor;
  }

  return { ok: true, entryNames: names };
}
