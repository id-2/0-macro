import { createSignal } from 'solid-js';

export type XcodeAction = 'build' | 'test' | 'analyze' | 'clean';
export type XcodeConfiguration = 'debug' | 'release';
export type XcodeBuildState =
  | 'idle'
  | 'queued'
  | 'running'
  | 'succeeded'
  | 'failed'
  | 'unavailable';

export interface XcodeDiagnostic {
  readonly severity: 'error' | 'warning';
  readonly message: string;
  readonly file?: string;
  readonly line?: number;
  readonly column?: number;
  readonly target?: string;
}

export interface XcodeTestFailure {
  readonly testName: string;
  readonly message: string;
  readonly suite?: string;
  readonly file?: string;
  readonly line?: number;
}

export interface XcresultSummary {
  readonly status: string;
  readonly errorCount: number;
  readonly warningCount: number;
  readonly testFailureCount: number;
  readonly diagnostics: readonly XcodeDiagnostic[];
  readonly testFailures: readonly XcodeTestFailure[];
  readonly truncated: boolean;
}

export interface XcodeRunRecord {
  readonly runId: string;
  readonly scheme: string;
  readonly action: XcodeAction;
  readonly configuration: XcodeConfiguration;
  readonly destination?: string;
  readonly state: XcodeBuildState;
  readonly errorCode?: string;
  readonly summary?: XcresultSummary;
  readonly createdAtMs: number;
}

export interface ValidationResult<T> {
  readonly ok: boolean;
  readonly value?: T;
  readonly errorKey?: string;
}

const MAX_SCHEME_LEN = 128;
const MAX_DESTINATION_LEN = 256;
const MAX_PROJECT_PATH_LEN = 512;
const DISALLOWED_SHELL_CHARS = /[;|&$`<>\n\r]/;

export function hasControlChar(raw: string): boolean {
  for (let i = 0; i < raw.length; i += 1) {
    const code = raw.charCodeAt(i);
    if (code <= 0x1f || code === 0x7f) return true;
  }
  return false;
}

export function validateScheme(raw: string): ValidationResult<string> {
  const trimmed = raw.trim();
  if (trimmed.length === 0 || trimmed.length > MAX_SCHEME_LEN) {
    return { ok: false, errorKey: 'error_invalid_scheme' };
  }
  if (
    trimmed.startsWith('-') ||
    hasControlChar(trimmed) ||
    DISALLOWED_SHELL_CHARS.test(trimmed)
  ) {
    return { ok: false, errorKey: 'error_invalid_scheme' };
  }
  return { ok: true, value: trimmed };
}

export function validateDestination(
  raw: string
): ValidationResult<string | undefined> {
  const trimmed = raw.trim();
  if (trimmed.length === 0) return { ok: true, value: undefined };
  if (
    trimmed.length > MAX_DESTINATION_LEN ||
    trimmed.startsWith('-') ||
    hasControlChar(trimmed) ||
    DISALLOWED_SHELL_CHARS.test(trimmed)
  ) {
    return { ok: false, errorKey: 'error_invalid_destination' };
  }
  return { ok: true, value: trimmed };
}

export function validateProjectPath(
  raw: string
): ValidationResult<string | undefined> {
  const trimmed = raw.trim();
  if (trimmed.length === 0) return { ok: true, value: undefined };
  if (
    trimmed.length > MAX_PROJECT_PATH_LEN ||
    trimmed.includes('\0') ||
    hasControlChar(trimmed) ||
    trimmed.includes('://')
  ) {
    return { ok: false, errorKey: 'error_invalid_project_path' };
  }
  const segments = trimmed.split(/[/\\]/);
  if (segments.some((seg) => seg === '..')) {
    return { ok: false, errorKey: 'error_invalid_project_path' };
  }
  return { ok: true, value: trimmed };
}

function asRecord(value: unknown): Record<string, unknown> | undefined {
  if (typeof value === 'object' && value !== null && !Array.isArray(value)) {
    return value as Record<string, unknown>;
  }
  return undefined;
}

function readStr(
  obj: Record<string, unknown>,
  keys: readonly string[]
): string | undefined {
  for (const key of keys) {
    const val = obj[key];
    if (typeof val === 'string' && val.length > 0) return val;
    const wrapped = asRecord(val);
    if (wrapped && typeof wrapped._value === 'string' && wrapped._value) {
      return wrapped._value;
    }
  }
  return undefined;
}

function readNum(
  obj: Record<string, unknown>,
  keys: readonly string[]
): number | undefined {
  for (const key of keys) {
    const val = obj[key];
    if (typeof val === 'number' && Number.isFinite(val)) {
      return Math.max(0, Math.floor(val));
    }
    const wrapped = asRecord(val);
    if (wrapped && typeof wrapped._value === 'string') {
      const parsed = Number.parseInt(wrapped._value, 10);
      if (Number.isFinite(parsed) && parsed >= 0) return parsed;
    }
  }
  return undefined;
}

function collectArray(
  root: unknown,
  path: readonly string[]
): readonly unknown[] {
  let cursor: unknown = root;
  for (const key of path) {
    const rec = asRecord(cursor);
    if (!rec || !(key in rec)) return [];
    cursor = rec[key];
  }
  if (Array.isArray(cursor)) return cursor;
  const wrapped = asRecord(cursor);
  if (wrapped && Array.isArray(wrapped._values)) return wrapped._values;
  return [];
}

function parseDiagnostic(
  raw: unknown,
  severity: 'error' | 'warning'
): XcodeDiagnostic | undefined {
  const rec = asRecord(raw);
  if (!rec) return undefined;
  const message = readStr(rec, ['message', 'issueType']);
  if (!message) return undefined;
  return {
    severity,
    message,
    file: readStr(rec, ['file', 'documentLocationInCreatingWorkspace']),
    line: readNum(rec, ['line', 'startingLineNumber']),
    column: readNum(rec, ['column', 'startingColumnNumber']),
    target: readStr(rec, ['target', 'producingTarget']),
  };
}

function parseTestFailure(raw: unknown): XcodeTestFailure | undefined {
  const rec = asRecord(raw);
  if (!rec) return undefined;
  const testName = readStr(rec, ['testName', 'testCaseName', 'name']);
  if (!testName) return undefined;
  return {
    testName,
    message: readStr(rec, ['message', 'failureMessage']) ?? 'test failure',
    suite: readStr(rec, ['suite', 'testSuiteName']),
    file: readStr(rec, ['file', 'documentLocationInCreatingWorkspace']),
    line: readNum(rec, ['line', 'startingLineNumber']),
  };
}

export function parseXcresultJson(
  raw: string,
  maxDiagnostics = 50
): ValidationResult<XcresultSummary> {
  const trimmed = raw.trim();
  if (trimmed.length === 0) {
    return { ok: false, errorKey: 'error_invalid_xcresult' };
  }
  let parsed: unknown;
  try {
    parsed = JSON.parse(trimmed);
  } catch {
    return { ok: false, errorKey: 'error_invalid_xcresult' };
  }
  const root = asRecord(parsed);
  if (!root) {
    return { ok: false, errorKey: 'error_invalid_xcresult' };
  }

  const limit = Math.min(200, Math.max(1, Math.floor(maxDiagnostics)));
  const diagnostics: XcodeDiagnostic[] = [];
  const testFailures: XcodeTestFailure[] = [];

  for (const item of [
    ...collectArray(root, ['issues', 'errorSummaries']),
    ...collectArray(root, ['errors']),
  ]) {
    const diag = parseDiagnostic(item, 'error');
    if (diag) diagnostics.push(diag);
  }
  for (const item of [
    ...collectArray(root, ['issues', 'warningSummaries']),
    ...collectArray(root, ['warnings']),
  ]) {
    const diag = parseDiagnostic(item, 'warning');
    if (diag) diagnostics.push(diag);
  }
  for (const item of [
    ...collectArray(root, ['issues', 'testFailureSummaries']),
    ...collectArray(root, ['testFailures']),
  ]) {
    const failure = parseTestFailure(item);
    if (failure) testFailures.push(failure);
  }

  for (const action of collectArray(root, ['actions'])) {
    for (const item of collectArray(action, [
      'buildResult',
      'issues',
      'errorSummaries',
    ])) {
      const diag = parseDiagnostic(item, 'error');
      if (diag) diagnostics.push(diag);
    }
    for (const item of collectArray(action, [
      'buildResult',
      'issues',
      'warningSummaries',
    ])) {
      const diag = parseDiagnostic(item, 'warning');
      if (diag) diagnostics.push(diag);
    }
    for (const item of collectArray(action, [
      'actionResult',
      'issues',
      'testFailureSummaries',
    ])) {
      const failure = parseTestFailure(item);
      if (failure) testFailures.push(failure);
    }
  }

  const errorCount = diagnostics.filter((d) => d.severity === 'error').length;
  const warningCount = diagnostics.filter(
    (d) => d.severity === 'warning'
  ).length;
  const testFailureCount = testFailures.length;
  const truncated = diagnostics.length > limit || testFailures.length > limit;
  const status =
    readStr(root, ['buildStatus', 'status']) ??
    (errorCount > 0 || testFailureCount > 0 ? 'failed' : 'unknown');

  return {
    ok: true,
    value: {
      status,
      errorCount,
      warningCount,
      testFailureCount,
      diagnostics: diagnostics.slice(0, limit),
      testFailures: testFailures.slice(0, limit),
      truncated,
    },
  };
}

export interface XcodeSharedState {
  readonly runnerAvailable: boolean;
  readonly latestState: XcodeBuildState;
  readonly latestSummary: XcresultSummary | undefined;
  readonly runs: readonly XcodeRunRecord[];
}

const initialSharedState: XcodeSharedState = {
  runnerAvailable: false,
  latestState: 'idle',
  latestSummary: undefined,
  runs: [],
};

const [sharedState, setSharedState] =
  createSignal<XcodeSharedState>(initialSharedState);

export function getXcodeState(): XcodeSharedState {
  return sharedState();
}

export function resetXcodeState(): void {
  setSharedState(initialSharedState);
}

let runCounter = 0;

export function queueBuildFailClosed(
  schemeRaw: string,
  action: XcodeAction,
  configuration: XcodeConfiguration,
  destinationRaw: string
): ValidationResult<XcodeRunRecord> {
  const scheme = validateScheme(schemeRaw);
  if (!scheme.ok || !scheme.value) {
    return { ok: false, errorKey: scheme.errorKey };
  }
  const dest = validateDestination(destinationRaw);
  if (!dest.ok) {
    return { ok: false, errorKey: dest.errorKey };
  }
  runCounter += 1;
  const record: XcodeRunRecord = {
    runId: `xcode-run-${runCounter}`,
    scheme: scheme.value,
    action,
    configuration,
    destination: dest.value,
    state: 'unavailable',
    errorCode: 'executor_unavailable',
    createdAtMs: Date.now(),
  };
  setSharedState((prev) => ({
    ...prev,
    runnerAvailable: false,
    latestState: 'unavailable',
    runs: [record, ...prev.runs].slice(0, 20),
  }));
  return {
    ok: false,
    value: record,
    errorKey: 'error_executor_unavailable',
  };
}

export function applyParsedXcresult(summary: XcresultSummary): void {
  const failed = summary.errorCount > 0 || summary.testFailureCount > 0;
  setSharedState((prev) => ({
    ...prev,
    latestState: failed ? 'failed' : prev.latestState,
    latestSummary: summary,
  }));
}

export function clearParsedXcresult(): void {
  setSharedState((prev) => ({
    ...prev,
    latestSummary: undefined,
    latestState: prev.runs[0]?.state ?? 'idle',
  }));
}
