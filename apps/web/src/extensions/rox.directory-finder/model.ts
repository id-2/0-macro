import { createSignal } from 'solid-js';

export interface PathValidationResult {
  readonly ok: boolean;
  readonly normalized?: string;
  readonly errorKey?: string;
}

export interface RevealAttempt {
  readonly sequence: number;
  readonly rawPath: string;
  readonly normalizedPath?: string;
  readonly outcome: 'dispatched' | 'bridge_unavailable' | 'rejected';
  readonly reasonKey: string;
}

export interface NativeFinderBridge {
  reveal(normalizedPath: string): Promise<void>;
}

const MAX_PATH_LEN = 1024;
const WINDOWS_DRIVE_REGEX = /^[A-Za-z]:[/\\]/;
const URI_SCHEME_REGEX = /^[A-Za-z][A-Za-z0-9+.-]*:/;

function hasControlOrNul(raw: string): boolean {
  for (let i = 0; i < raw.length; i += 1) {
    const code = raw.charCodeAt(i);
    if (code === 0 || code <= 0x1f || code === 0x7f) return true;
  }
  return false;
}

export function normalizeRevealPath(raw: string): PathValidationResult {
  const trimmed = raw.trim();
  if (trimmed.length === 0) {
    return { ok: false, errorKey: 'error_empty_path' };
  }
  if (trimmed.length > MAX_PATH_LEN) {
    return { ok: false, errorKey: 'error_path_too_long' };
  }
  if (hasControlOrNul(trimmed) || /%00/i.test(trimmed)) {
    return { ok: false, errorKey: 'error_control_char' };
  }

  let decodedCheck = trimmed;
  try {
    decodedCheck = decodeURIComponent(trimmed);
  } catch {
    // Keep original trimmed string for segment inspection when not valid URI encoding.
  }
  if (hasControlOrNul(decodedCheck)) {
    return { ok: false, errorKey: 'error_control_char' };
  }

  if (
    !WINDOWS_DRIVE_REGEX.test(trimmed) &&
    (URI_SCHEME_REGEX.test(trimmed) || trimmed.includes('://'))
  ) {
    return { ok: false, errorKey: 'error_non_local_scheme' };
  }

  const rawSegments = trimmed.split(/[/\\]/);
  const decodedSegments = decodedCheck.split(/[/\\]/);
  if (
    rawSegments.some((s) => s === '..') ||
    decodedSegments.some((s) => s === '..') ||
    /%2e%2e/i.test(trimmed)
  ) {
    return { ok: false, errorKey: 'error_path_traversal' };
  }

  const isWinDrive = WINDOWS_DRIVE_REGEX.test(trimmed);
  const isAbsPosix = trimmed.startsWith('/');
  const sep = isWinDrive ? '\\' : '/';
  const drivePrefix = isWinDrive ? trimmed.slice(0, 2) : '';
  const body = isWinDrive ? trimmed.slice(2) : trimmed;
  const parts = body.split(/[/\\]+/).filter((p) => p.length > 0 && p !== '.');

  if (parts.length === 0) {
    if (isWinDrive) return { ok: true, normalized: `${drivePrefix}\\` };
    if (isAbsPosix) return { ok: true, normalized: '/' };
    return { ok: false, errorKey: 'error_empty_path' };
  }

  const normalized = isWinDrive
    ? `${drivePrefix}\\${parts.join(sep)}`
    : isAbsPosix
      ? `/${parts.join(sep)}`
      : parts.join(sep);

  return { ok: true, normalized };
}

export function parentDirectory(normalized: string): string {
  const isWin = WINDOWS_DRIVE_REGEX.test(normalized);
  const sep = isWin ? '\\' : '/';
  const idx = normalized.lastIndexOf(sep);
  if (idx <= 0) return isWin ? `${normalized.slice(0, 2)}\\` : '/';
  return normalized.slice(0, idx);
}

let activeBridge: NativeFinderBridge | undefined;
let attemptSeq = 0;
const [attemptsSignal, setAttemptsSignal] = createSignal<
  readonly RevealAttempt[]
>([]);

export function setNativeFinderBridgeForTest(
  bridge: NativeFinderBridge | undefined
): void {
  activeBridge = bridge;
}

export function isNativeFinderAvailable(): boolean {
  return activeBridge !== undefined;
}

export function getRevealAttempts(): readonly RevealAttempt[] {
  return attemptsSignal();
}

export function resetDirectoryFinderState(): void {
  activeBridge = undefined;
  attemptSeq = 0;
  setAttemptsSignal([]);
}

function recordAttempt(
  rawPath: string,
  outcome: RevealAttempt['outcome'],
  reasonKey: string,
  normalizedPath?: string
): RevealAttempt {
  attemptSeq += 1;
  const entry: RevealAttempt = {
    sequence: attemptSeq,
    rawPath,
    normalizedPath,
    outcome,
    reasonKey,
  };
  setAttemptsSignal((prev) => [entry, ...prev].slice(0, 20));
  return entry;
}

export async function revealPathSafely(
  rawPath: string,
  options?: { preferParentDir?: boolean; isFile?: boolean }
): Promise<{
  ok: boolean;
  reason: 'dispatched' | 'bridge_unavailable' | 'rejected';
  normalized?: string;
  toastKey: string;
}> {
  const checked = normalizeRevealPath(rawPath);
  if (!checked.ok || !checked.normalized) {
    const key = checked.errorKey ?? 'error_empty_path';
    recordAttempt(rawPath, 'rejected', key);
    return { ok: false, reason: 'rejected', toastKey: key };
  }

  const target =
    options?.isFile && options.preferParentDir
      ? parentDirectory(checked.normalized)
      : checked.normalized;

  if (!activeBridge) {
    recordAttempt(
      rawPath,
      'bridge_unavailable',
      'ui_bridge_fallback_toast',
      target
    );
    return {
      ok: false,
      reason: 'bridge_unavailable',
      normalized: target,
      toastKey: 'ui_bridge_fallback_toast',
    };
  }

  await activeBridge.reveal(target);
  recordAttempt(rawPath, 'dispatched', 'ui_reveal_dispatched_toast', target);
  return {
    ok: true,
    reason: 'dispatched',
    normalized: target,
    toastKey: 'ui_reveal_dispatched_toast',
  };
}
