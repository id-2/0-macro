import type {
  CallErrorCode,
  Capability,
  ComposerSourceRequest,
  HostEvent,
  ObjectRef,
  PackageId,
  SettingValue,
  SidebarTarget,
  SlotId,
  StyleSlotTarget,
  TransformTarget,
} from '../index';

export const SANDBOX_PROTOCOL_VERSION = 1 as const;
export const SANDBOX_CHANNEL = 'rox.extension-sandbox.v1' as const;
export const SANDBOX_MAX_UI_DEPTH = 8;
export const SANDBOX_MAX_UI_NODES = 200;
export const SANDBOX_MAX_TEXT_LENGTH = 8_192;

export type SandboxUiTone =
  | 'neutral'
  | 'accent'
  | 'positive'
  | 'warning'
  | 'danger';

/**
 * Safe, structured-cloneable declarative UI tree returned by sandboxed worker
 * slot, panel, settingsPage, and chatCard views. Raw HTML and inline styles
 * are never accepted across the worker boundary.
 */
export type SandboxUiNode =
  | {
      readonly kind: 'text';
      readonly text: string;
      readonly tone?: SandboxUiTone;
      readonly mono?: boolean;
    }
  | {
      readonly kind: 'badge';
      readonly label: string;
      readonly tone?: SandboxUiTone;
    }
  | {
      readonly kind: 'stack';
      readonly direction?: 'row' | 'column';
      readonly gap?: 'xs' | 'sm' | 'md';
      readonly children: readonly SandboxUiNode[];
    }
  | {
      readonly kind: 'card';
      readonly title?: string;
      readonly subtitle?: string;
      readonly children: readonly SandboxUiNode[];
    }
  | {
      readonly kind: 'keyValue';
      readonly items: readonly {
        readonly label: string;
        readonly value: string;
      }[];
    }
  | {
      readonly kind: 'link';
      readonly label: string;
      readonly href: string;
    }
  | {
      readonly kind: 'button';
      readonly label: string;
      readonly commandId?: string;
      readonly actionId?: string;
      readonly disabled?: boolean;
    }
  | {
      readonly kind: 'empty';
    };

export type SandboxTransformScalar = string | number | boolean | null;

export interface SandboxTransformItem {
  readonly id: string;
  readonly fields: Readonly<
    Record<
      string,
      SandboxTransformScalar | readonly SandboxTransformScalar[] | undefined
    >
  >;
}

export interface SandboxTransformInput {
  readonly target: TransformTarget;
  readonly items: readonly SandboxTransformItem[];
  readonly showHidden: boolean;
}

export interface SandboxTransformDecoration {
  readonly badges: readonly string[];
  readonly label?: string;
  readonly group?: string;
}

export interface SandboxTransformOutput {
  readonly ids: readonly string[];
  readonly hidden: readonly string[];
  readonly decorations: Readonly<Record<string, SandboxTransformDecoration>>;
}

export type SandboxRenderViewRequest =
  | {
      readonly surface: 'slot';
      readonly slot: SlotId;
      readonly slotProps: Readonly<Record<string, unknown>>;
      readonly target?: ObjectRef;
    }
  | {
      readonly surface: 'panel' | 'settingsPage';
      readonly target?: ObjectRef;
    }
  | {
      readonly surface: 'chatCard';
      readonly callId: string;
      readonly result: unknown;
      readonly canSubmit: boolean;
      readonly target?: ObjectRef;
    };

export interface SandboxViewActionRequest {
  readonly actionId: string;
  readonly contributionId?: string;
  readonly target?: ObjectRef;
  readonly callId?: string;
  readonly answer?: unknown;
}

export interface SerializedSandboxError {
  readonly code: CallErrorCode | 'handler_error';
  readonly capability?: Capability;
  readonly message: string;
}

export interface SandboxActivationSnapshot {
  readonly packageId: PackageId;
  readonly version: string;
  readonly profileId: string;
  readonly installId: string;
  readonly locale: string;
  readonly namespace: string;
}

export interface SandboxSettingDeclaration {
  readonly key: string;
  readonly defaultValue: SettingValue;
}

export interface SandboxSidebarGroupResult {
  readonly groups: readonly {
    readonly id: string;
    readonly label: string;
    readonly itemIds: readonly string[];
    readonly icon?: string;
    readonly badgeCount?: number;
    readonly collapsed?: boolean;
  }[];
  readonly bulkActions?: readonly {
    readonly id: string;
    readonly label: string;
    readonly destructive?: boolean;
  }[];
}

export type HostCallTarget = 'data' | 'storage' | 'settings' | 'ui';

export type HostToWorkerMessage =
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'init';
      readonly requestId: string;
      readonly protocolVersion: typeof SANDBOX_PROTOCOL_VERSION;
      readonly packageId: PackageId;
      readonly version: string;
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'activate';
      readonly requestId: string;
      readonly context: SandboxActivationSnapshot;
      readonly declaredCapabilities: readonly Capability[];
      readonly grantedCapabilities: readonly Capability[];
      readonly declaredSettings: readonly SandboxSettingDeclaration[];
      readonly settings: Readonly<Record<string, SettingValue>>;
      readonly translations?: Readonly<Record<string, string>>;
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'deactivate';
      readonly requestId: string;
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'runCommand';
      readonly requestId: string;
      readonly handlerName: string;
      readonly contributionId?: string;
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'runObjectAction';
      readonly requestId: string;
      readonly handlerName: string;
      readonly contributionId?: string;
      readonly objects: readonly ObjectRef[];
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'runTransform';
      readonly requestId: string;
      readonly handlerName: string;
      readonly contributionId?: string;
      readonly input: SandboxTransformInput;
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'renderSlotView';
      readonly requestId: string;
      readonly handlerName: string;
      readonly contributionId?: string;
      readonly view: SandboxRenderViewRequest;
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'runViewAction';
      readonly requestId: string;
      readonly handlerName: string;
      readonly action: SandboxViewActionRequest;
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'emitEvent';
      readonly requestId: string;
      readonly handlerName?: string;
      readonly contributionId?: string;
      readonly event: HostEvent;
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'runComposerSource';
      readonly requestId: string;
      readonly handlerName: string;
      readonly contributionId?: string;
      readonly request: ComposerSourceRequest;
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'runSidebarGroup';
      readonly requestId: string;
      readonly handlerName: string;
      readonly contributionId?: string;
      readonly target: SidebarTarget;
      readonly items: readonly ObjectRef[];
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'runSidebarBulkAction';
      readonly requestId: string;
      readonly handlerName: string;
      readonly actionId: string;
      readonly itemIds: readonly string[];
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'runStyleSlot';
      readonly requestId: string;
      readonly handlerName: string;
      readonly contributionId?: string;
      readonly slot: StyleSlotTarget;
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'diagnose';
      readonly requestId: string;
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'hostCallResult';
      readonly callId: string;
      readonly ok: true;
      readonly value: unknown;
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'hostCallResult';
      readonly callId: string;
      readonly ok: false;
      readonly error: SerializedSandboxError;
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'abortCall';
      readonly targetRequestId: string;
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'updateState';
      readonly grantedCapabilities?: readonly Capability[];
      readonly settings?: Readonly<Record<string, SettingValue>>;
    };

export type WorkerToHostMessage =
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'initResult';
      readonly requestId: string;
      readonly protocolVersion: typeof SANDBOX_PROTOCOL_VERSION;
      readonly handlerNames: readonly string[];
      readonly transformNames: readonly string[];
      readonly viewActionNames: readonly string[];
      readonly hasActivate: boolean;
      readonly hasDeactivate: boolean;
      readonly hasDiagnose: boolean;
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'response';
      readonly requestId: string;
      readonly ok: true;
      readonly value?: unknown;
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'response';
      readonly requestId: string;
      readonly ok: false;
      readonly error: SerializedSandboxError;
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'hostCall';
      readonly callId: string;
      readonly target: HostCallTarget;
      readonly method: string;
      readonly args: readonly unknown[];
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'abortCall';
      readonly targetRequestId: string;
    }
  | {
      readonly channel: typeof SANDBOX_CHANNEL;
      readonly kind: 'hostLog';
      readonly level: 'info' | 'warn' | 'error';
      readonly code: string;
      readonly fields?: Readonly<Record<string, string | number | boolean>>;
    };

/**
 * Minimal structured-clone endpoint satisfied by both `DedicatedWorkerGlobalScope`
 * inside a Worker and `MessagePort` in tests or custom sandboxes.
 */
export interface SandboxMessageEndpoint {
  postMessage(message: unknown): void;
  addEventListener(
    type: 'message',
    listener: (event: MessageEvent<unknown>) => void
  ): void;
  removeEventListener(
    type: 'message',
    listener: (event: MessageEvent<unknown>) => void
  ): void;
  start?(): void;
  close?(): void;
}

const VALID_TONES = new Set<SandboxUiTone>([
  'neutral',
  'accent',
  'positive',
  'warning',
  'danger',
]);

const FORBIDDEN_UI_KEYS = [
  'html',
  'innerHTML',
  'outerHTML',
  'dangerouslySetInnerHTML',
] as const;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isBoundedText(
  value: unknown,
  max = SANDBOX_MAX_TEXT_LENGTH
): value is string {
  return typeof value === 'string' && value.length <= max;
}

function parseTone(
  value: unknown
): { ok: true; tone: SandboxUiTone | undefined } | { ok: false } {
  if (value === undefined) return { ok: true, tone: undefined };
  if (typeof value === 'string' && VALID_TONES.has(value as SandboxUiTone)) {
    return { ok: true, tone: value as SandboxUiTone };
  }
  return { ok: false };
}

export function isSafeSandboxLinkHref(href: string): boolean {
  if (href.length === 0 || href.length > 2_048) return false;
  try {
    const parsed = new URL(href);
    return (
      parsed.protocol === 'https:' &&
      parsed.username === '' &&
      parsed.password === ''
    );
  } catch {
    return false;
  }
}

type ValidationBudget = { count: number };

function validateChildren(
  raw: unknown,
  depth: number,
  budget: ValidationBudget
): { ok: true; children: SandboxUiNode[] } | { ok: false; reason: string } {
  if (!Array.isArray(raw)) {
    return { ok: false, reason: 'Expected children array' };
  }
  const children: SandboxUiNode[] = [];
  for (const item of raw) {
    const checked = validateNodeAt(item, depth + 1, budget);
    if (!checked.ok) return checked;
    children.push(checked.node);
  }
  return { ok: true, children };
}

function validateTextOrBadge(
  raw: Record<string, unknown>
): { ok: true; node: SandboxUiNode } | { ok: false; reason: string } {
  const tone = parseTone(raw.tone);
  if (!tone.ok) return { ok: false, reason: 'Invalid UI tone' };
  if (raw.kind === 'text') {
    if (!isBoundedText(raw.text))
      return { ok: false, reason: 'Invalid text node' };
    if (raw.mono !== undefined && typeof raw.mono !== 'boolean') {
      return { ok: false, reason: 'Invalid mono flag' };
    }
    return {
      ok: true,
      node: {
        kind: 'text',
        text: raw.text,
        ...(tone.tone ? { tone: tone.tone } : {}),
        ...(raw.mono ? { mono: true } : {}),
      },
    };
  }
  if (!isBoundedText(raw.label, 256)) {
    return { ok: false, reason: 'Invalid badge label' };
  }
  return {
    ok: true,
    node: {
      kind: 'badge',
      label: raw.label,
      ...(tone.tone ? { tone: tone.tone } : {}),
    },
  };
}

function validateContainerNode(
  raw: Record<string, unknown>,
  depth: number,
  budget: ValidationBudget
): { ok: true; node: SandboxUiNode } | { ok: false; reason: string } {
  const children = validateChildren(raw.children, depth, budget);
  if (!children.ok) return children;
  if (raw.kind === 'stack') {
    const dir = raw.direction;
    if (dir !== undefined && dir !== 'row' && dir !== 'column') {
      return { ok: false, reason: 'Invalid stack direction' };
    }
    const gap = raw.gap;
    if (gap !== undefined && gap !== 'xs' && gap !== 'sm' && gap !== 'md') {
      return { ok: false, reason: 'Invalid stack gap' };
    }
    return {
      ok: true,
      node: {
        kind: 'stack',
        ...(dir ? { direction: dir } : {}),
        ...(gap ? { gap } : {}),
        children: children.children,
      },
    };
  }
  if (raw.title !== undefined && !isBoundedText(raw.title, 256)) {
    return { ok: false, reason: 'Invalid card title' };
  }
  if (raw.subtitle !== undefined && !isBoundedText(raw.subtitle, 512)) {
    return { ok: false, reason: 'Invalid card subtitle' };
  }
  return {
    ok: true,
    node: {
      kind: 'card',
      ...(raw.title !== undefined ? { title: raw.title } : {}),
      ...(raw.subtitle !== undefined ? { subtitle: raw.subtitle } : {}),
      children: children.children,
    },
  };
}

function validateKeyValueNode(
  raw: Record<string, unknown>,
  budget: ValidationBudget
): { ok: true; node: SandboxUiNode } | { ok: false; reason: string } {
  if (!Array.isArray(raw.items) || raw.items.length > 50) {
    return { ok: false, reason: 'Invalid keyValue items' };
  }
  const items: { label: string; value: string }[] = [];
  for (const entry of raw.items) {
    budget.count += 1;
    if (budget.count > SANDBOX_MAX_UI_NODES) {
      return { ok: false, reason: 'UI node budget exceeded' };
    }
    if (
      !isRecord(entry) ||
      !isBoundedText(entry.label, 256) ||
      !isBoundedText(entry.value, 1_024)
    ) {
      return { ok: false, reason: 'Invalid keyValue row' };
    }
    items.push({ label: entry.label, value: entry.value });
  }
  return { ok: true, node: { kind: 'keyValue', items } };
}

function validateInteractiveNode(
  raw: Record<string, unknown>
): { ok: true; node: SandboxUiNode } | { ok: false; reason: string } {
  if (!isBoundedText(raw.label, 256) || raw.label.trim().length === 0) {
    return {
      ok: false,
      reason: 'Interactive UI node requires non-empty label',
    };
  }
  if (raw.kind === 'link') {
    if (typeof raw.href !== 'string' || !isSafeSandboxLinkHref(raw.href)) {
      return { ok: false, reason: 'Unsafe link href in sandbox UI node' };
    }
    return {
      ok: true,
      node: { kind: 'link', label: raw.label, href: raw.href },
    };
  }
  if (
    raw.commandId !== undefined &&
    (!isBoundedText(raw.commandId, 128) || raw.commandId.length === 0)
  ) {
    return { ok: false, reason: 'Invalid button commandId' };
  }
  if (
    raw.actionId !== undefined &&
    (!isBoundedText(raw.actionId, 128) || raw.actionId.length === 0)
  ) {
    return { ok: false, reason: 'Invalid button actionId' };
  }
  if (raw.disabled !== undefined && typeof raw.disabled !== 'boolean') {
    return { ok: false, reason: 'Invalid button disabled flag' };
  }
  return {
    ok: true,
    node: {
      kind: 'button',
      label: raw.label,
      ...(raw.commandId !== undefined ? { commandId: raw.commandId } : {}),
      ...(raw.actionId !== undefined ? { actionId: raw.actionId } : {}),
      ...(raw.disabled ? { disabled: true } : {}),
    },
  };
}

function validateNodeAt(
  raw: unknown,
  depth: number,
  budget: ValidationBudget
): { ok: true; node: SandboxUiNode } | { ok: false; reason: string } {
  if (depth > SANDBOX_MAX_UI_DEPTH) {
    return { ok: false, reason: 'UI tree exceeds maximum nesting depth' };
  }
  budget.count += 1;
  if (budget.count > SANDBOX_MAX_UI_NODES) {
    return { ok: false, reason: 'UI node budget exceeded' };
  }
  if (!isRecord(raw) || typeof raw.kind !== 'string') {
    return { ok: false, reason: 'Expected UI node object with kind' };
  }
  for (const forbidden of FORBIDDEN_UI_KEYS) {
    if (forbidden in raw) {
      return { ok: false, reason: 'Raw HTML fields are forbidden' };
    }
  }
  switch (raw.kind) {
    case 'empty':
      return { ok: true, node: { kind: 'empty' } };
    case 'text':
    case 'badge':
      return validateTextOrBadge(raw);
    case 'stack':
    case 'card':
      return validateContainerNode(raw, depth, budget);
    case 'keyValue':
      return validateKeyValueNode(raw, budget);
    case 'link':
    case 'button':
      return validateInteractiveNode(raw);
    default:
      return { ok: false, reason: 'Unsupported UI node kind' };
  }
}

/**
 * Validates and sanitizes an untrusted UI node tree received across `postMessage`.
 */
export function validateSandboxUiNode(
  value: unknown
): { ok: true; node: SandboxUiNode } | { ok: false; reason: string } {
  return validateNodeAt(value, 0, { count: 0 });
}
