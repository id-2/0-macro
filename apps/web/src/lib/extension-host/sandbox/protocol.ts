/**
 * Main-thread boundary validators and wire protocol re-exports for sandboxed
 * external extension Web Workers. Every inbound message from a worker is
 * untrusted data and must pass structural validation before dispatch.
 */
import {
  type CallErrorCode,
  type Capability,
  type HostCallTarget,
  type HostToWorkerMessage,
  isSafeSandboxLinkHref,
  SANDBOX_CHANNEL,
  SANDBOX_MAX_TEXT_LENGTH,
  SANDBOX_MAX_UI_DEPTH,
  SANDBOX_MAX_UI_NODES,
  SANDBOX_PROTOCOL_VERSION,
  type SandboxActivationSnapshot,
  type SandboxMessageEndpoint,
  type SandboxRenderViewRequest,
  type SandboxSettingDeclaration,
  type SandboxSidebarGroupResult,
  type SandboxTransformDecoration,
  type SandboxTransformInput,
  type SandboxTransformItem,
  type SandboxTransformOutput,
  type SandboxTransformScalar,
  type SandboxUiNode,
  type SandboxUiTone,
  type SandboxViewActionRequest,
  type SerializedSandboxError,
  validateSandboxUiNode,
  type WorkerToHostMessage,
} from '@rox-one/extension-sdk';
import { DATA_CAPABILITIES, type DataMethod } from '../primitives/broker';
import type {
  TransformDecoration,
  TransformOutput,
} from '../primitives/transforms';

export {
  type HostCallTarget,
  type HostToWorkerMessage,
  isSafeSandboxLinkHref,
  SANDBOX_CHANNEL,
  SANDBOX_MAX_TEXT_LENGTH,
  SANDBOX_MAX_UI_DEPTH,
  SANDBOX_MAX_UI_NODES,
  SANDBOX_PROTOCOL_VERSION,
  type SandboxActivationSnapshot,
  type SandboxMessageEndpoint,
  type SandboxRenderViewRequest,
  type SandboxSettingDeclaration,
  type SandboxSidebarGroupResult,
  type SandboxTransformDecoration,
  type SandboxTransformInput,
  type SandboxTransformItem,
  type SandboxTransformOutput,
  type SandboxTransformScalar,
  type SandboxUiNode,
  type SandboxUiTone,
  type SandboxViewActionRequest,
  type SerializedSandboxError,
  validateSandboxUiNode,
  type WorkerToHostMessage,
};

const CALL_ERROR_CODES = new Set<string>([
  'permission_denied',
  'permission_revoked',
  'quota_exceeded',
  'deactivated',
  'host_unavailable',
  'invalid_input',
  'not_found',
  'forbidden',
  'catalog_untrusted',
  'catalog_stale',
  'handler_error',
]);

const HOST_CALL_TARGETS = new Set<HostCallTarget>([
  'data',
  'storage',
  'settings',
  'ui',
]);

const STORAGE_METHODS = new Set(['get', 'set', 'delete', 'list']);
const SETTINGS_METHODS = new Set(['set']);
const UI_METHODS = new Set(['open', 'openBeside', 'toast']);
const LOG_LEVELS = new Set(['info', 'warn', 'error']);

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isStringArray(value: unknown, maxLen = 500): value is string[] {
  return (
    Array.isArray(value) &&
    value.length <= maxLen &&
    value.every((item) => typeof item === 'string' && item.length <= 256)
  );
}

export function isAllowedDataMethod(method: string): method is DataMethod {
  return Object.hasOwn(DATA_CAPABILITIES, method);
}

export function isAllowedHostCall(
  target: HostCallTarget,
  method: string
): boolean {
  switch (target) {
    case 'data':
      return isAllowedDataMethod(method);
    case 'storage':
      return STORAGE_METHODS.has(method);
    case 'settings':
      return SETTINGS_METHODS.has(method);
    case 'ui':
      return UI_METHODS.has(method);
  }
}

function parseSerializedError(
  raw: unknown
): SerializedSandboxError | undefined {
  if (!isRecord(raw)) return undefined;
  const code =
    typeof raw.code === 'string' && CALL_ERROR_CODES.has(raw.code)
      ? (raw.code as CallErrorCode | 'handler_error')
      : 'handler_error';
  const message =
    typeof raw.message === 'string'
      ? raw.message.slice(0, 1_024)
      : 'Worker error';
  const capability =
    typeof raw.capability === 'string' && raw.capability.length <= 128
      ? (raw.capability as Capability)
      : undefined;
  return {
    code,
    ...(capability ? { capability } : {}),
    message,
  };
}

function parseInitResult(
  raw: Record<string, unknown>
): WorkerToHostMessage | undefined {
  if (
    typeof raw.requestId !== 'string' ||
    raw.protocolVersion !== SANDBOX_PROTOCOL_VERSION ||
    !isStringArray(raw.handlerNames) ||
    !isStringArray(raw.transformNames) ||
    !isStringArray(raw.viewActionNames) ||
    typeof raw.hasActivate !== 'boolean' ||
    typeof raw.hasDeactivate !== 'boolean' ||
    typeof raw.hasDiagnose !== 'boolean'
  ) {
    return undefined;
  }
  return {
    channel: SANDBOX_CHANNEL,
    kind: 'initResult',
    requestId: raw.requestId,
    protocolVersion: SANDBOX_PROTOCOL_VERSION,
    handlerNames: [...raw.handlerNames],
    transformNames: [...raw.transformNames],
    viewActionNames: [...raw.viewActionNames],
    hasActivate: raw.hasActivate,
    hasDeactivate: raw.hasDeactivate,
    hasDiagnose: raw.hasDiagnose,
  };
}

function parseResponseMessage(
  raw: Record<string, unknown>
): WorkerToHostMessage | undefined {
  if (typeof raw.requestId !== 'string' || typeof raw.ok !== 'boolean') {
    return undefined;
  }
  if (raw.ok) {
    return {
      channel: SANDBOX_CHANNEL,
      kind: 'response',
      requestId: raw.requestId,
      ok: true,
      ...(raw.value !== undefined ? { value: raw.value } : {}),
    };
  }
  const error = parseSerializedError(raw.error) ?? {
    code: 'handler_error',
    message: 'Worker request failed',
  };
  return {
    channel: SANDBOX_CHANNEL,
    kind: 'response',
    requestId: raw.requestId,
    ok: false,
    error,
  };
}

function parseHostCallMessage(
  raw: Record<string, unknown>
): WorkerToHostMessage | undefined {
  if (
    typeof raw.callId !== 'string' ||
    typeof raw.target !== 'string' ||
    !HOST_CALL_TARGETS.has(raw.target as HostCallTarget) ||
    typeof raw.method !== 'string' ||
    !Array.isArray(raw.args) ||
    raw.args.length > 8
  ) {
    return undefined;
  }
  return {
    channel: SANDBOX_CHANNEL,
    kind: 'hostCall',
    callId: raw.callId,
    target: raw.target as HostCallTarget,
    method: raw.method,
    args: [...raw.args],
  };
}

function parseLogFields(
  raw: unknown
): Readonly<Record<string, string | number | boolean>> | undefined {
  if (raw === undefined) return undefined;
  if (!isRecord(raw)) return undefined;
  const clean: Record<string, string | number | boolean> = {};
  const entries = Object.entries(raw);
  if (entries.length > 32) return undefined;
  for (const [key, val] of entries) {
    if (
      key === '__proto__' ||
      key === 'constructor' ||
      key === 'prototype' ||
      key.length > 64
    ) {
      continue;
    }
    if (
      typeof val === 'string' ||
      typeof val === 'number' ||
      typeof val === 'boolean'
    ) {
      clean[key] = typeof val === 'string' ? val.slice(0, 512) : val;
    }
  }
  return clean;
}

/**
 * Parses and sanitizes one inbound `postMessage` payload from an untrusted worker.
 */
export function parseWorkerToHostMessage(
  raw: unknown
): WorkerToHostMessage | undefined {
  if (!isRecord(raw) || raw.channel !== SANDBOX_CHANNEL) return undefined;
  switch (raw.kind) {
    case 'initResult':
      return parseInitResult(raw);
    case 'response':
      return parseResponseMessage(raw);
    case 'hostCall':
      return parseHostCallMessage(raw);
    case 'abortCall':
      return typeof raw.targetRequestId === 'string'
        ? {
            channel: SANDBOX_CHANNEL,
            kind: 'abortCall',
            targetRequestId: raw.targetRequestId,
          }
        : undefined;
    case 'hostLog':
      if (
        typeof raw.level !== 'string' ||
        !LOG_LEVELS.has(raw.level) ||
        typeof raw.code !== 'string' ||
        raw.code.length === 0 ||
        raw.code.length > 128
      ) {
        return undefined;
      }
      return {
        channel: SANDBOX_CHANNEL,
        kind: 'hostLog',
        level: raw.level as 'info' | 'warn' | 'error',
        code: raw.code,
        ...(raw.fields !== undefined
          ? { fields: parseLogFields(raw.fields) }
          : {}),
      };
    default:
      return undefined;
  }
}

/**
 * Validates a `runTransform` output payload before checking id preservation
 * with `keepsContract` from `../primitives/transforms`.
 */
export function parseSandboxTransformOutput(
  raw: unknown
): TransformOutput | undefined {
  if (!isRecord(raw)) return undefined;
  if (!isStringArray(raw.ids, 5_000) || !isStringArray(raw.hidden, 5_000)) {
    return undefined;
  }
  if (!isRecord(raw.decorations)) return undefined;
  const decorations: Record<string, TransformDecoration> = {};
  for (const [id, entry] of Object.entries(raw.decorations)) {
    if (
      id === '__proto__' ||
      id === 'constructor' ||
      id === 'prototype' ||
      !isRecord(entry) ||
      !isStringArray(entry.badges, 16)
    ) {
      return undefined;
    }
    if (entry.label !== undefined && typeof entry.label !== 'string') {
      return undefined;
    }
    if (entry.group !== undefined && typeof entry.group !== 'string') {
      return undefined;
    }
    decorations[id] = {
      badges: [...entry.badges],
      ...(entry.label !== undefined ? { label: entry.label } : {}),
      ...(entry.group !== undefined ? { group: entry.group } : {}),
    };
  }
  return {
    ids: [...raw.ids],
    hidden: [...raw.hidden],
    decorations,
  };
}
