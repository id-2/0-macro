import { createSignal } from 'solid-js';

export type EmulatorActionKind =
  | 'back'
  | 'home'
  | 'recent'
  | 'tap'
  | 'text'
  | 'shutdown'
  | 'screenshot';

export type AdbLogOutcome = 'recorded' | 'refused' | 'unavailable';

export interface AdbLogEntry {
  readonly sequence: number;
  readonly target: string;
  readonly commandPreview: string;
  readonly outcome: AdbLogOutcome;
  readonly detail: string;
}

export interface ValidationResult<T> {
  readonly ok: boolean;
  readonly value?: T;
  readonly errorKey?: string;
}

const EMULATOR_SERIAL_REGEX = /^emulator-(\d{4,5})$/;
const AVD_NAME_REGEX = /^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$/;
const MAX_LOG_ENTRIES_DEFAULT = 50;

export function validateEmulatorSerial(raw: string): ValidationResult<string> {
  const trimmed = raw.trim();
  const match = EMULATOR_SERIAL_REGEX.exec(trimmed);
  if (!match?.[1]) {
    return { ok: false, errorKey: 'error_physical_device_refused' };
  }
  const port = Number.parseInt(match[1], 10);
  if (!Number.isInteger(port) || port < 1024 || port > 65535) {
    return { ok: false, errorKey: 'error_physical_device_refused' };
  }
  return { ok: true, value: `emulator-${port}` };
}

export function validateAvdName(raw: string): ValidationResult<string> {
  const trimmed = raw.trim();
  if (!AVD_NAME_REGEX.test(trimmed) || trimmed.includes('..')) {
    return { ok: false, errorKey: 'error_invalid_avd_name' };
  }
  return { ok: true, value: trimmed };
}

function previewCommand(serial: string, kind: EmulatorActionKind): string {
  switch (kind) {
    case 'back':
      return `adb -s ${serial} shell input keyevent KEYCODE_BACK`;
    case 'home':
      return `adb -s ${serial} shell input keyevent KEYCODE_HOME`;
    case 'recent':
      return `adb -s ${serial} shell input keyevent KEYCODE_APP_SWITCH`;
    case 'tap':
      return `adb -s ${serial} shell input tap 0 0`;
    case 'text':
      return `adb -s ${serial} shell input text <redacted>`;
    case 'shutdown':
      return `adb -s ${serial} emu kill`;
    case 'screenshot':
      return `adb -s ${serial} exec-out screencap -p`;
  }
}

export interface AndroidEmulatorState {
  readonly activeSerial: string | undefined;
  readonly selectedAvd: string;
  readonly coldBoot: boolean;
  readonly adbLog: readonly AdbLogEntry[];
}

const initialState: AndroidEmulatorState = {
  activeSerial: undefined,
  selectedAvd: 'Pixel_8_API_35',
  coldBoot: false,
  adbLog: [],
};

const [emuState, setEmuState] =
  createSignal<AndroidEmulatorState>(initialState);
let logSeq = 0;

export function getAndroidEmuState(): AndroidEmulatorState {
  return emuState();
}

export function resetAndroidEmuState(): void {
  logSeq = 0;
  setEmuState(initialState);
}

export function setSelectedAvd(avd: string): void {
  setEmuState((prev) => ({ ...prev, selectedAvd: avd }));
}

export function setColdBoot(coldBoot: boolean): void {
  setEmuState((prev) => ({ ...prev, coldBoot }));
}

function appendLog(
  target: string,
  commandPreview: string,
  outcome: AdbLogOutcome,
  detail: string,
  maxEntries = MAX_LOG_ENTRIES_DEFAULT
): void {
  logSeq += 1;
  const entry: AdbLogEntry = {
    sequence: logSeq,
    target,
    commandPreview,
    outcome,
    detail,
  };
  const limit = Math.min(200, Math.max(10, Math.floor(maxEntries)));
  setEmuState((prev) => ({
    ...prev,
    adbLog: [entry, ...prev.adbLog].slice(0, limit),
  }));
}

export function selectEmulatorSerial(
  rawSerial: string,
  maxEntries = MAX_LOG_ENTRIES_DEFAULT
): ValidationResult<string> {
  const checked = validateEmulatorSerial(rawSerial);
  if (!checked.ok || !checked.value) {
    appendLog(
      rawSerial.trim() || '(empty)',
      'adb select-serial (blocked)',
      'refused',
      'physical_device_refused',
      maxEntries
    );
    return checked;
  }
  setEmuState((prev) => ({ ...prev, activeSerial: checked.value }));
  return checked;
}

export function bootAvdFailClosed(
  rawAvd: string,
  coldBoot: boolean,
  maxEntries = MAX_LOG_ENTRIES_DEFAULT
): ValidationResult<string> {
  const checked = validateAvdName(rawAvd);
  if (!checked.ok || !checked.value) {
    appendLog(
      rawAvd.trim() || '(empty)',
      'emulator -avd (blocked)',
      'refused',
      'invalid_avd_name',
      maxEntries
    );
    return checked;
  }
  const cmd = coldBoot
    ? `emulator -avd ${checked.value} -no-snapshot-load`
    : `emulator -avd ${checked.value}`;
  appendLog(
    checked.value,
    cmd,
    'unavailable',
    'executor_unavailable',
    maxEntries
  );
  return { ok: false, errorKey: 'error_executor_unavailable' };
}

export function dispatchEmulatorActionFailClosed(
  rawSerial: string,
  kind: EmulatorActionKind,
  maxEntries = MAX_LOG_ENTRIES_DEFAULT
): ValidationResult<string> {
  const checked = validateEmulatorSerial(rawSerial);
  if (!checked.ok || !checked.value) {
    appendLog(
      rawSerial.trim() || '(empty)',
      `adb ${kind} (blocked)`,
      'refused',
      'physical_device_refused',
      maxEntries
    );
    return checked;
  }
  appendLog(
    checked.value,
    previewCommand(checked.value, kind),
    'unavailable',
    'executor_unavailable',
    maxEntries
  );
  return { ok: false, errorKey: 'error_executor_unavailable' };
}
