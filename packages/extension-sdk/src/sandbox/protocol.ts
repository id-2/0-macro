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
export const SANDBOX_MAX_CODE_LENGTH = 32_768;

export type SandboxUiTone =
  | 'neutral'
  | 'accent'
  | 'positive'
  | 'warning'
  | 'danger';

export const SANDBOX_ICON_NAMES = [
  'arrow-right',
  'bell',
  'bug',
  'calendar',
  'caret-down',
  'caret-right',
  'check',
  'check-circle',
  'clock',
  'code',
  'copy',
  'database',
  'download',
  'file',
  'folder',
  'gear',
  'git-branch',
  'globe',
  'info',
  'lightning',
  'link',
  'lock',
  'minus',
  'pause',
  'play',
  'plus',
  'sparkle',
  'star',
  'stop',
  'terminal',
  'trash',
  'upload',
  'user',
  'users',
  'warning',
  'warning-circle',
  'x',
  'x-circle',
] as const;

export type SandboxIconName = (typeof SANDBOX_ICON_NAMES)[number];

export type SandboxChartMark = 'bar' | 'line' | 'area' | 'scatter' | 'pie';

export interface SandboxChartPoint {
  readonly x: string | number;
  readonly y: number | null;
}

export interface SandboxChartSeries {
  readonly name: string;
  readonly points: readonly SandboxChartPoint[];
}

export type SandboxDiffFileKind = 'added' | 'modified' | 'deleted' | 'renamed';

export interface SandboxDiffFile {
  readonly path: string;
  readonly previousPath?: string;
  readonly kind: SandboxDiffFileKind;
  readonly additions: number;
  readonly deletions: number;
  readonly binary?: boolean;
  readonly patchOmitted?: boolean;
}

export type SandboxTableCell = string | number | boolean | null;

export interface SandboxTableColumn {
  readonly key: string;
  readonly label: string;
  readonly align?: 'left' | 'center' | 'right';
}

export interface SandboxTabItem {
  readonly id: string;
  readonly label: string;
  readonly badge?: string;
  readonly content: SandboxUiNode;
}

export interface SandboxListItem {
  readonly id: string;
  readonly title: string;
  readonly detail?: string;
  readonly badge?: string;
  readonly tone?: SandboxUiTone;
  readonly actionId?: string;
  readonly commandId?: string;
}

export interface SandboxSelectOption {
  readonly value: string;
  readonly label: string;
}

export type SandboxStepStatus = 'pending' | 'current' | 'done' | 'blocked';

export interface SandboxStepItem {
  readonly id: string;
  readonly title: string;
  readonly detail?: string;
  readonly status: SandboxStepStatus;
}

export interface SandboxTimelineItem {
  readonly id: string;
  readonly time: string;
  readonly title: string;
  readonly detail?: string;
  readonly tone?: SandboxUiTone;
}

export const SANDBOX_UI_NODE_KINDS = [
  'text',
  'badge',
  'stack',
  'card',
  'keyValue',
  'link',
  'button',
  'empty',
  'row',
  'grid',
  'tabs',
  'table',
  'metric',
  'progress',
  'gauge',
  'chart',
  'code',
  'diff',
  'list',
  'input',
  'select',
  'toggle',
  'slider',
  'callout',
  'divider',
  'details',
  'steps',
  'timeline',
  'markdown',
  'image',
  'icon',
] as const;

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
    }
  | {
      readonly kind: 'row';
      readonly gap?: 'xs' | 'sm' | 'md';
      readonly align?: 'start' | 'center' | 'end' | 'stretch';
      readonly justify?: 'start' | 'center' | 'end' | 'between';
      readonly wrap?: boolean;
      readonly children: readonly SandboxUiNode[];
    }
  | {
      readonly kind: 'grid';
      readonly columns?: 1 | 2 | 3 | 4;
      readonly gap?: 'xs' | 'sm' | 'md';
      readonly children: readonly SandboxUiNode[];
    }
  | {
      readonly kind: 'tabs';
      readonly label: string;
      readonly activeId?: string;
      readonly items: readonly SandboxTabItem[];
    }
  | {
      readonly kind: 'table';
      readonly caption?: string;
      readonly columns: readonly SandboxTableColumn[];
      readonly rows: readonly Readonly<Record<string, SandboxTableCell>>[];
    }
  | {
      readonly kind: 'metric';
      readonly label: string;
      readonly value: string;
      readonly delta?: string;
      readonly note?: string;
      readonly tone?: SandboxUiTone;
    }
  | {
      readonly kind: 'progress';
      readonly label: string;
      readonly value: number;
      readonly max?: number;
      readonly tone?: SandboxUiTone;
      readonly showPercent?: boolean;
    }
  | {
      readonly kind: 'gauge';
      readonly label: string;
      readonly value: number;
      readonly min?: number;
      readonly max?: number;
      readonly unit?: string;
      readonly tone?: SandboxUiTone;
    }
  | {
      readonly kind: 'chart';
      readonly title: string;
      readonly mark: SandboxChartMark;
      readonly xLabel: string;
      readonly series: readonly SandboxChartSeries[];
      readonly stack?: boolean;
    }
  | {
      readonly kind: 'code';
      readonly code: string;
      readonly language?: string;
      readonly filename?: string;
      readonly wrap?: boolean;
    }
  | {
      readonly kind: 'diff';
      readonly patch: string;
      readonly files: readonly SandboxDiffFile[];
      readonly diffStyle?: 'unified' | 'split';
    }
  | {
      readonly kind: 'list';
      readonly ordered?: boolean;
      readonly items: readonly SandboxListItem[];
    }
  | {
      readonly kind: 'input';
      readonly fieldId: string;
      readonly label?: string;
      readonly placeholder?: string;
      readonly value?: string;
      readonly disabled?: boolean;
      readonly actionId?: string;
    }
  | {
      readonly kind: 'select';
      readonly fieldId: string;
      readonly label?: string;
      readonly placeholder?: string;
      readonly value?: string;
      readonly disabled?: boolean;
      readonly options: readonly SandboxSelectOption[];
      readonly actionId?: string;
    }
  | {
      readonly kind: 'toggle';
      readonly fieldId: string;
      readonly label: string;
      readonly checked: boolean;
      readonly disabled?: boolean;
      readonly actionId?: string;
    }
  | {
      readonly kind: 'slider';
      readonly fieldId: string;
      readonly label: string;
      readonly value: number;
      readonly min?: number;
      readonly max?: number;
      readonly step?: number;
      readonly disabled?: boolean;
      readonly actionId?: string;
    }
  | {
      readonly kind: 'callout';
      readonly title?: string;
      readonly text: string;
      readonly tone?: SandboxUiTone;
    }
  | {
      readonly kind: 'divider';
      readonly label?: string;
    }
  | {
      readonly kind: 'details';
      readonly summary: string;
      readonly defaultOpen?: boolean;
      readonly children: readonly SandboxUiNode[];
    }
  | {
      readonly kind: 'steps';
      readonly items: readonly SandboxStepItem[];
    }
  | {
      readonly kind: 'timeline';
      readonly items: readonly SandboxTimelineItem[];
    }
  | {
      readonly kind: 'markdown';
      readonly text: string;
    }
  | {
      readonly kind: 'image';
      readonly src: string;
      readonly alt: string;
      readonly caption?: string;
      readonly aspect?: 'auto' | 'square' | 'video';
    }
  | {
      readonly kind: 'icon';
      readonly name: SandboxIconName;
      readonly label?: string;
      readonly tone?: SandboxUiTone;
      readonly size?: 'xs' | 'sm' | 'md' | 'lg';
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
  readonly fieldId?: string;
  readonly value?: string | number | boolean;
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
  'srcDoc',
  'style',
  '__proto__',
  'constructor',
  'prototype',
] as const;

const VALID_ICON_NAMES = new Set<string>(SANDBOX_ICON_NAMES);
const VALID_CHART_MARKS = new Set<SandboxChartMark>([
  'bar',
  'line',
  'area',
  'scatter',
  'pie',
]);
const VALID_DIFF_KINDS = new Set<SandboxDiffFileKind>([
  'added',
  'modified',
  'deleted',
  'renamed',
]);
const VALID_STEP_STATUSES = new Set<SandboxStepStatus>([
  'pending',
  'current',
  'done',
  'blocked',
]);
const VALID_GAPS = new Set(['xs', 'sm', 'md']);
const VALID_ALIGN = new Set(['start', 'center', 'end', 'stretch']);
const VALID_JUSTIFY = new Set(['start', 'center', 'end', 'between']);
const VALID_COL_ALIGN = new Set(['left', 'center', 'right']);
const VALID_ICON_SIZES = new Set(['xs', 'sm', 'md', 'lg']);
const VALID_ASPECTS = new Set(['auto', 'square', 'video']);

function hasForbiddenKey(raw: Record<string, unknown>): boolean {
  for (const forbidden of FORBIDDEN_UI_KEYS) {
    if (Object.hasOwn(raw, forbidden)) return true;
  }
  return false;
}

function isFiniteNumber(value: unknown): value is number {
  return typeof value === 'number' && Number.isFinite(value);
}

function isNonNegativeInt(value: unknown): value is number {
  return isFiniteNumber(value) && Number.isInteger(value) && value >= 0;
}

function isSafeId(value: unknown, max = 128): value is string {
  return typeof value === 'string' && value.length > 0 && value.length <= max;
}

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

export const isSafeSandboxImageSrc = isSafeSandboxLinkHref;

type ValidationBudget = { count: number };

function consumeBudget(budget: ValidationBudget): boolean {
  budget.count += 1;
  return budget.count <= SANDBOX_MAX_UI_NODES;
}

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
    if (
      gap !== undefined &&
      (typeof gap !== 'string' || !VALID_GAPS.has(gap))
    ) {
      return { ok: false, reason: 'Invalid stack gap' };
    }
    return {
      ok: true,
      node: {
        kind: 'stack',
        ...(dir ? { direction: dir } : {}),
        ...(gap ? { gap: gap as 'xs' | 'sm' | 'md' } : {}),
        children: children.children,
      },
    };
  }
  if (raw.kind === 'row') {
    if (
      raw.gap !== undefined &&
      (typeof raw.gap !== 'string' || !VALID_GAPS.has(raw.gap))
    ) {
      return { ok: false, reason: 'Invalid row gap' };
    }
    if (
      raw.align !== undefined &&
      (typeof raw.align !== 'string' || !VALID_ALIGN.has(raw.align))
    ) {
      return { ok: false, reason: 'Invalid row align' };
    }
    if (
      raw.justify !== undefined &&
      (typeof raw.justify !== 'string' || !VALID_JUSTIFY.has(raw.justify))
    ) {
      return { ok: false, reason: 'Invalid row justify' };
    }
    if (raw.wrap !== undefined && typeof raw.wrap !== 'boolean') {
      return { ok: false, reason: 'Invalid row wrap flag' };
    }
    return {
      ok: true,
      node: {
        kind: 'row',
        ...(raw.gap ? { gap: raw.gap as 'xs' | 'sm' | 'md' } : {}),
        ...(raw.align
          ? { align: raw.align as 'start' | 'center' | 'end' | 'stretch' }
          : {}),
        ...(raw.justify
          ? { justify: raw.justify as 'start' | 'center' | 'end' | 'between' }
          : {}),
        ...(raw.wrap !== undefined ? { wrap: raw.wrap } : {}),
        children: children.children,
      },
    };
  }
  if (raw.kind === 'grid') {
    if (
      raw.columns !== undefined &&
      raw.columns !== 1 &&
      raw.columns !== 2 &&
      raw.columns !== 3 &&
      raw.columns !== 4
    ) {
      return { ok: false, reason: 'Invalid grid columns' };
    }
    if (
      raw.gap !== undefined &&
      (typeof raw.gap !== 'string' || !VALID_GAPS.has(raw.gap))
    ) {
      return { ok: false, reason: 'Invalid grid gap' };
    }
    return {
      ok: true,
      node: {
        kind: 'grid',
        ...(raw.columns !== undefined ? { columns: raw.columns } : {}),
        ...(raw.gap ? { gap: raw.gap as 'xs' | 'sm' | 'md' } : {}),
        children: children.children,
      },
    };
  }
  if (raw.kind === 'details') {
    if (!isBoundedText(raw.summary, 256) || raw.summary.trim().length === 0) {
      return { ok: false, reason: 'Invalid details summary' };
    }
    if (raw.defaultOpen !== undefined && typeof raw.defaultOpen !== 'boolean') {
      return { ok: false, reason: 'Invalid details defaultOpen flag' };
    }
    return {
      ok: true,
      node: {
        kind: 'details',
        summary: raw.summary,
        ...(raw.defaultOpen !== undefined
          ? { defaultOpen: raw.defaultOpen }
          : {}),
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
    if (!consumeBudget(budget)) {
      return { ok: false, reason: 'UI node budget exceeded' };
    }
    if (
      !isRecord(entry) ||
      hasForbiddenKey(entry) ||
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
  if (raw.commandId !== undefined && !isSafeId(raw.commandId)) {
    return { ok: false, reason: 'Invalid button commandId' };
  }
  if (raw.actionId !== undefined && !isSafeId(raw.actionId)) {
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

function validateTabsNode(
  raw: Record<string, unknown>,
  depth: number,
  budget: ValidationBudget
): { ok: true; node: SandboxUiNode } | { ok: false; reason: string } {
  if (!isBoundedText(raw.label, 256) || raw.label.trim().length === 0) {
    return { ok: false, reason: 'Invalid tabs label' };
  }
  if (raw.activeId !== undefined && !isSafeId(raw.activeId)) {
    return { ok: false, reason: 'Invalid tabs activeId' };
  }
  if (
    !Array.isArray(raw.items) ||
    raw.items.length === 0 ||
    raw.items.length > 16
  ) {
    return { ok: false, reason: 'Invalid tabs items' };
  }
  const items: SandboxTabItem[] = [];
  const seen = new Set<string>();
  for (const entry of raw.items) {
    if (!isRecord(entry) || hasForbiddenKey(entry)) {
      return { ok: false, reason: 'Invalid tab item' };
    }
    if (
      !isSafeId(entry.id) ||
      seen.has(entry.id) ||
      !isBoundedText(entry.label, 128) ||
      entry.label.trim().length === 0
    ) {
      return { ok: false, reason: 'Invalid tab item id or label' };
    }
    if (entry.badge !== undefined && !isBoundedText(entry.badge, 64)) {
      return { ok: false, reason: 'Invalid tab badge' };
    }
    seen.add(entry.id);
    const content = validateNodeAt(entry.content, depth + 1, budget);
    if (!content.ok) return content;
    items.push({
      id: entry.id,
      label: entry.label,
      ...(entry.badge !== undefined ? { badge: entry.badge } : {}),
      content: content.node,
    });
  }
  return {
    ok: true,
    node: {
      kind: 'tabs',
      label: raw.label,
      ...(raw.activeId !== undefined ? { activeId: raw.activeId } : {}),
      items,
    },
  };
}

function validateTableNode(
  raw: Record<string, unknown>,
  budget: ValidationBudget
): { ok: true; node: SandboxUiNode } | { ok: false; reason: string } {
  if (raw.caption !== undefined && !isBoundedText(raw.caption, 256)) {
    return { ok: false, reason: 'Invalid table caption' };
  }
  if (
    !Array.isArray(raw.columns) ||
    raw.columns.length === 0 ||
    raw.columns.length > 16
  ) {
    return { ok: false, reason: 'Invalid table columns' };
  }
  if (!Array.isArray(raw.rows) || raw.rows.length > 100) {
    return { ok: false, reason: 'Invalid table rows' };
  }
  const columns: SandboxTableColumn[] = [];
  const colKeys = new Set<string>();
  for (const col of raw.columns) {
    if (!isRecord(col) || hasForbiddenKey(col)) {
      return { ok: false, reason: 'Invalid table column' };
    }
    if (!isSafeId(col.key, 64) || colKeys.has(col.key)) {
      return { ok: false, reason: 'Invalid table column key' };
    }
    if (!isBoundedText(col.label, 128)) {
      return { ok: false, reason: 'Invalid table column label' };
    }
    if (
      col.align !== undefined &&
      (typeof col.align !== 'string' || !VALID_COL_ALIGN.has(col.align))
    ) {
      return { ok: false, reason: 'Invalid table column alignment' };
    }
    colKeys.add(col.key);
    columns.push({
      key: col.key,
      label: col.label,
      ...(col.align ? { align: col.align as 'left' | 'center' | 'right' } : {}),
    });
  }
  const rows: Record<string, SandboxTableCell>[] = [];
  for (const row of raw.rows) {
    if (!consumeBudget(budget)) {
      return { ok: false, reason: 'UI node budget exceeded' };
    }
    if (!isRecord(row) || hasForbiddenKey(row)) {
      return { ok: false, reason: 'Invalid table row' };
    }
    const cleanRow: Record<string, SandboxTableCell> = {};
    for (const key of colKeys) {
      if (!Object.hasOwn(row, key)) {
        cleanRow[key] = null;
        continue;
      }
      const cell = row[key];
      if (cell === null || typeof cell === 'boolean') {
        cleanRow[key] = cell;
      } else if (isFiniteNumber(cell)) {
        cleanRow[key] = cell;
      } else if (isBoundedText(cell, 1_024)) {
        cleanRow[key] = cell;
      } else {
        return { ok: false, reason: 'Invalid table cell value' };
      }
    }
    rows.push(cleanRow);
  }
  return {
    ok: true,
    node: {
      kind: 'table',
      ...(raw.caption !== undefined ? { caption: raw.caption } : {}),
      columns,
      rows,
    },
  };
}

function validateMetricOrCallout(
  raw: Record<string, unknown>
): { ok: true; node: SandboxUiNode } | { ok: false; reason: string } {
  const tone = parseTone(raw.tone);
  if (!tone.ok) return { ok: false, reason: 'Invalid UI tone' };
  if (raw.kind === 'metric') {
    if (!isBoundedText(raw.label, 256) || !isBoundedText(raw.value, 256)) {
      return { ok: false, reason: 'Invalid metric label or value' };
    }
    if (raw.delta !== undefined && !isBoundedText(raw.delta, 64)) {
      return { ok: false, reason: 'Invalid metric delta' };
    }
    if (raw.note !== undefined && !isBoundedText(raw.note, 256)) {
      return { ok: false, reason: 'Invalid metric note' };
    }
    return {
      ok: true,
      node: {
        kind: 'metric',
        label: raw.label,
        value: raw.value,
        ...(raw.delta !== undefined ? { delta: raw.delta } : {}),
        ...(raw.note !== undefined ? { note: raw.note } : {}),
        ...(tone.tone ? { tone: tone.tone } : {}),
      },
    };
  }
  if (raw.title !== undefined && !isBoundedText(raw.title, 256)) {
    return { ok: false, reason: 'Invalid callout title' };
  }
  if (!isBoundedText(raw.text)) {
    return { ok: false, reason: 'Invalid callout text' };
  }
  return {
    ok: true,
    node: {
      kind: 'callout',
      ...(raw.title !== undefined ? { title: raw.title } : {}),
      text: raw.text,
      ...(tone.tone ? { tone: tone.tone } : {}),
    },
  };
}

function validateProgressOrGauge(
  raw: Record<string, unknown>
): { ok: true; node: SandboxUiNode } | { ok: false; reason: string } {
  const tone = parseTone(raw.tone);
  if (!tone.ok) return { ok: false, reason: 'Invalid UI tone' };
  if (!isBoundedText(raw.label, 256) || !isFiniteNumber(raw.value)) {
    return { ok: false, reason: 'Invalid progress/gauge label or value' };
  }
  if (raw.max !== undefined && !isFiniteNumber(raw.max)) {
    return { ok: false, reason: 'Invalid progress/gauge max' };
  }
  if (raw.kind === 'progress') {
    if (raw.max !== undefined && raw.max <= 0) {
      return { ok: false, reason: 'Progress max must be positive' };
    }
    if (raw.showPercent !== undefined && typeof raw.showPercent !== 'boolean') {
      return { ok: false, reason: 'Invalid progress showPercent flag' };
    }
    return {
      ok: true,
      node: {
        kind: 'progress',
        label: raw.label,
        value: raw.value,
        ...(raw.max !== undefined ? { max: raw.max } : {}),
        ...(tone.tone ? { tone: tone.tone } : {}),
        ...(raw.showPercent !== undefined
          ? { showPercent: raw.showPercent }
          : {}),
      },
    };
  }
  if (raw.min !== undefined && !isFiniteNumber(raw.min)) {
    return { ok: false, reason: 'Invalid gauge min' };
  }
  const minVal = raw.min ?? 0;
  const maxVal = raw.max ?? 100;
  if (maxVal <= minVal) {
    return { ok: false, reason: 'Gauge max must exceed min' };
  }
  if (raw.unit !== undefined && !isBoundedText(raw.unit, 32)) {
    return { ok: false, reason: 'Invalid gauge unit' };
  }
  return {
    ok: true,
    node: {
      kind: 'gauge',
      label: raw.label,
      value: raw.value,
      ...(raw.min !== undefined ? { min: raw.min } : {}),
      ...(raw.max !== undefined ? { max: raw.max } : {}),
      ...(raw.unit !== undefined ? { unit: raw.unit } : {}),
      ...(tone.tone ? { tone: tone.tone } : {}),
    },
  };
}

function validateChartNode(
  raw: Record<string, unknown>,
  budget: ValidationBudget
): { ok: true; node: SandboxUiNode } | { ok: false; reason: string } {
  if (!isBoundedText(raw.title, 256) || !isBoundedText(raw.xLabel, 128)) {
    return { ok: false, reason: 'Invalid chart title or xLabel' };
  }
  if (
    typeof raw.mark !== 'string' ||
    !VALID_CHART_MARKS.has(raw.mark as SandboxChartMark)
  ) {
    return { ok: false, reason: 'Invalid chart mark' };
  }
  if (raw.stack !== undefined && typeof raw.stack !== 'boolean') {
    return { ok: false, reason: 'Invalid chart stack flag' };
  }
  if (
    !Array.isArray(raw.series) ||
    raw.series.length === 0 ||
    raw.series.length > 9
  ) {
    return { ok: false, reason: 'Invalid chart series' };
  }
  let totalPoints = 0;
  const series: SandboxChartSeries[] = [];
  for (const s of raw.series) {
    if (!isRecord(s) || hasForbiddenKey(s)) {
      return { ok: false, reason: 'Invalid chart series entry' };
    }
    if (!isBoundedText(s.name, 128) || !Array.isArray(s.points)) {
      return { ok: false, reason: 'Invalid chart series name or points' };
    }
    const points: SandboxChartPoint[] = [];
    for (const p of s.points) {
      totalPoints += 1;
      if (totalPoints > 200 || !consumeBudget(budget)) {
        return { ok: false, reason: 'Chart point budget exceeded' };
      }
      if (!isRecord(p) || hasForbiddenKey(p)) {
        return { ok: false, reason: 'Invalid chart point' };
      }
      const xValid = isFiniteNumber(p.x) || isBoundedText(p.x, 128);
      const yValid = p.y === null || isFiniteNumber(p.y);
      if (!xValid || !yValid) {
        return { ok: false, reason: 'Invalid chart point coordinates' };
      }
      points.push({ x: p.x as string | number, y: p.y as number | null });
    }
    series.push({ name: s.name, points });
  }
  return {
    ok: true,
    node: {
      kind: 'chart',
      title: raw.title,
      mark: raw.mark as SandboxChartMark,
      xLabel: raw.xLabel,
      series,
      ...(raw.stack !== undefined ? { stack: raw.stack } : {}),
    },
  };
}

function validateCodeOrDiff(
  raw: Record<string, unknown>,
  budget: ValidationBudget
): { ok: true; node: SandboxUiNode } | { ok: false; reason: string } {
  if (raw.kind === 'code') {
    if (!isBoundedText(raw.code, SANDBOX_MAX_CODE_LENGTH)) {
      return { ok: false, reason: 'Invalid code content' };
    }
    if (raw.language !== undefined && !isBoundedText(raw.language, 64)) {
      return { ok: false, reason: 'Invalid code language' };
    }
    if (raw.filename !== undefined && !isBoundedText(raw.filename, 256)) {
      return { ok: false, reason: 'Invalid code filename' };
    }
    if (raw.wrap !== undefined && typeof raw.wrap !== 'boolean') {
      return { ok: false, reason: 'Invalid code wrap flag' };
    }
    return {
      ok: true,
      node: {
        kind: 'code',
        code: raw.code,
        ...(raw.language !== undefined ? { language: raw.language } : {}),
        ...(raw.filename !== undefined ? { filename: raw.filename } : {}),
        ...(raw.wrap !== undefined ? { wrap: raw.wrap } : {}),
      },
    };
  }
  if (!isBoundedText(raw.patch, SANDBOX_MAX_CODE_LENGTH)) {
    return { ok: false, reason: 'Invalid diff patch' };
  }
  if (
    raw.diffStyle !== undefined &&
    raw.diffStyle !== 'unified' &&
    raw.diffStyle !== 'split'
  ) {
    return { ok: false, reason: 'Invalid diff style' };
  }
  if (!Array.isArray(raw.files) || raw.files.length > 20) {
    return { ok: false, reason: 'Invalid diff files list' };
  }
  const files: SandboxDiffFile[] = [];
  for (const file of raw.files) {
    if (!consumeBudget(budget)) {
      return { ok: false, reason: 'UI node budget exceeded' };
    }
    if (!isRecord(file) || hasForbiddenKey(file)) {
      return { ok: false, reason: 'Invalid diff file entry' };
    }
    if (
      !isBoundedText(file.path, 512) ||
      file.path.length === 0 ||
      typeof file.kind !== 'string' ||
      !VALID_DIFF_KINDS.has(file.kind as SandboxDiffFileKind) ||
      !isNonNegativeInt(file.additions) ||
      !isNonNegativeInt(file.deletions)
    ) {
      return { ok: false, reason: 'Invalid diff file metadata' };
    }
    if (
      file.previousPath !== undefined &&
      !isBoundedText(file.previousPath, 512)
    ) {
      return { ok: false, reason: 'Invalid diff previousPath' };
    }
    if (file.binary !== undefined && typeof file.binary !== 'boolean') {
      return { ok: false, reason: 'Invalid diff binary flag' };
    }
    if (
      file.patchOmitted !== undefined &&
      typeof file.patchOmitted !== 'boolean'
    ) {
      return { ok: false, reason: 'Invalid diff patchOmitted flag' };
    }
    files.push({
      path: file.path,
      ...(file.previousPath !== undefined
        ? { previousPath: file.previousPath }
        : {}),
      kind: file.kind as SandboxDiffFileKind,
      additions: file.additions,
      deletions: file.deletions,
      ...(file.binary !== undefined ? { binary: file.binary } : {}),
      ...(file.patchOmitted !== undefined
        ? { patchOmitted: file.patchOmitted }
        : {}),
    });
  }
  return {
    ok: true,
    node: {
      kind: 'diff',
      patch: raw.patch,
      files,
      ...(raw.diffStyle !== undefined ? { diffStyle: raw.diffStyle } : {}),
    },
  };
}

function validateListStepsOrTimeline(
  raw: Record<string, unknown>,
  budget: ValidationBudget
): { ok: true; node: SandboxUiNode } | { ok: false; reason: string } {
  const maxItems =
    raw.kind === 'steps' ? 30 : raw.kind === 'timeline' ? 50 : 100;
  if (!Array.isArray(raw.items) || raw.items.length > maxItems) {
    return { ok: false, reason: `Invalid ${raw.kind} items` };
  }
  if (raw.kind === 'list') {
    if (raw.ordered !== undefined && typeof raw.ordered !== 'boolean') {
      return { ok: false, reason: 'Invalid list ordered flag' };
    }
    const items: SandboxListItem[] = [];
    for (const entry of raw.items) {
      if (!consumeBudget(budget)) {
        return { ok: false, reason: 'UI node budget exceeded' };
      }
      if (!isRecord(entry) || hasForbiddenKey(entry)) {
        return { ok: false, reason: 'Invalid list item' };
      }
      const tone = parseTone(entry.tone);
      if (!tone.ok || !isSafeId(entry.id) || !isBoundedText(entry.title, 256)) {
        return { ok: false, reason: 'Invalid list item fields' };
      }
      if (entry.detail !== undefined && !isBoundedText(entry.detail, 512)) {
        return { ok: false, reason: 'Invalid list item detail' };
      }
      if (entry.badge !== undefined && !isBoundedText(entry.badge, 64)) {
        return { ok: false, reason: 'Invalid list item badge' };
      }
      if (entry.actionId !== undefined && !isSafeId(entry.actionId)) {
        return { ok: false, reason: 'Invalid list item actionId' };
      }
      if (entry.commandId !== undefined && !isSafeId(entry.commandId)) {
        return { ok: false, reason: 'Invalid list item commandId' };
      }
      items.push({
        id: entry.id,
        title: entry.title,
        ...(entry.detail !== undefined ? { detail: entry.detail } : {}),
        ...(entry.badge !== undefined ? { badge: entry.badge } : {}),
        ...(tone.tone ? { tone: tone.tone } : {}),
        ...(entry.actionId !== undefined ? { actionId: entry.actionId } : {}),
        ...(entry.commandId !== undefined
          ? { commandId: entry.commandId }
          : {}),
      });
    }
    return {
      ok: true,
      node: {
        kind: 'list',
        ...(raw.ordered !== undefined ? { ordered: raw.ordered } : {}),
        items,
      },
    };
  }
  if (raw.kind === 'steps') {
    const items: SandboxStepItem[] = [];
    for (const entry of raw.items) {
      if (!consumeBudget(budget)) {
        return { ok: false, reason: 'UI node budget exceeded' };
      }
      if (!isRecord(entry) || hasForbiddenKey(entry)) {
        return { ok: false, reason: 'Invalid step item' };
      }
      if (
        !isSafeId(entry.id) ||
        !isBoundedText(entry.title, 256) ||
        typeof entry.status !== 'string' ||
        !VALID_STEP_STATUSES.has(entry.status as SandboxStepStatus)
      ) {
        return { ok: false, reason: 'Invalid step item fields' };
      }
      if (entry.detail !== undefined && !isBoundedText(entry.detail, 512)) {
        return { ok: false, reason: 'Invalid step detail' };
      }
      items.push({
        id: entry.id,
        title: entry.title,
        status: entry.status as SandboxStepStatus,
        ...(entry.detail !== undefined ? { detail: entry.detail } : {}),
      });
    }
    return { ok: true, node: { kind: 'steps', items } };
  }
  const items: SandboxTimelineItem[] = [];
  for (const entry of raw.items) {
    if (!consumeBudget(budget)) {
      return { ok: false, reason: 'UI node budget exceeded' };
    }
    if (!isRecord(entry) || hasForbiddenKey(entry)) {
      return { ok: false, reason: 'Invalid timeline item' };
    }
    const tone = parseTone(entry.tone);
    if (
      !tone.ok ||
      !isSafeId(entry.id) ||
      !isBoundedText(entry.time, 64) ||
      !isBoundedText(entry.title, 256)
    ) {
      return { ok: false, reason: 'Invalid timeline item fields' };
    }
    if (entry.detail !== undefined && !isBoundedText(entry.detail, 512)) {
      return { ok: false, reason: 'Invalid timeline detail' };
    }
    items.push({
      id: entry.id,
      time: entry.time,
      title: entry.title,
      ...(entry.detail !== undefined ? { detail: entry.detail } : {}),
      ...(tone.tone ? { tone: tone.tone } : {}),
    });
  }
  return { ok: true, node: { kind: 'timeline', items } };
}

function validateControlNode(
  raw: Record<string, unknown>,
  budget: ValidationBudget
): { ok: true; node: SandboxUiNode } | { ok: false; reason: string } {
  if (!isSafeId(raw.fieldId)) {
    return { ok: false, reason: 'Control UI node requires valid fieldId' };
  }
  if (raw.disabled !== undefined && typeof raw.disabled !== 'boolean') {
    return { ok: false, reason: 'Invalid control disabled flag' };
  }
  if (raw.actionId !== undefined && !isSafeId(raw.actionId)) {
    return { ok: false, reason: 'Invalid control actionId' };
  }
  if (raw.kind === 'input') {
    if (raw.label !== undefined && !isBoundedText(raw.label, 256)) {
      return { ok: false, reason: 'Invalid input label' };
    }
    if (raw.placeholder !== undefined && !isBoundedText(raw.placeholder, 256)) {
      return { ok: false, reason: 'Invalid input placeholder' };
    }
    if (raw.value !== undefined && !isBoundedText(raw.value, 2_048)) {
      return { ok: false, reason: 'Invalid input value' };
    }
    return {
      ok: true,
      node: {
        kind: 'input',
        fieldId: raw.fieldId,
        ...(raw.label !== undefined ? { label: raw.label } : {}),
        ...(raw.placeholder !== undefined
          ? { placeholder: raw.placeholder }
          : {}),
        ...(raw.value !== undefined ? { value: raw.value } : {}),
        ...(raw.disabled ? { disabled: true } : {}),
        ...(raw.actionId !== undefined ? { actionId: raw.actionId } : {}),
      },
    };
  }
  if (raw.kind === 'select') {
    if (raw.label !== undefined && !isBoundedText(raw.label, 256)) {
      return { ok: false, reason: 'Invalid select label' };
    }
    if (raw.placeholder !== undefined && !isBoundedText(raw.placeholder, 256)) {
      return { ok: false, reason: 'Invalid select placeholder' };
    }
    if (raw.value !== undefined && !isBoundedText(raw.value, 256)) {
      return { ok: false, reason: 'Invalid select value' };
    }
    if (
      !Array.isArray(raw.options) ||
      raw.options.length === 0 ||
      raw.options.length > 50
    ) {
      return { ok: false, reason: 'Invalid select options' };
    }
    const options: SandboxSelectOption[] = [];
    for (const opt of raw.options) {
      if (!consumeBudget(budget)) {
        return { ok: false, reason: 'UI node budget exceeded' };
      }
      if (
        !isRecord(opt) ||
        hasForbiddenKey(opt) ||
        !isBoundedText(opt.value, 256) ||
        !isBoundedText(opt.label, 256)
      ) {
        return { ok: false, reason: 'Invalid select option' };
      }
      options.push({ value: opt.value, label: opt.label });
    }
    return {
      ok: true,
      node: {
        kind: 'select',
        fieldId: raw.fieldId,
        ...(raw.label !== undefined ? { label: raw.label } : {}),
        ...(raw.placeholder !== undefined
          ? { placeholder: raw.placeholder }
          : {}),
        ...(raw.value !== undefined ? { value: raw.value } : {}),
        ...(raw.disabled ? { disabled: true } : {}),
        options,
        ...(raw.actionId !== undefined ? { actionId: raw.actionId } : {}),
      },
    };
  }
  if (raw.kind === 'toggle') {
    if (!isBoundedText(raw.label, 256) || typeof raw.checked !== 'boolean') {
      return { ok: false, reason: 'Invalid toggle label or checked flag' };
    }
    return {
      ok: true,
      node: {
        kind: 'toggle',
        fieldId: raw.fieldId,
        label: raw.label,
        checked: raw.checked,
        ...(raw.disabled ? { disabled: true } : {}),
        ...(raw.actionId !== undefined ? { actionId: raw.actionId } : {}),
      },
    };
  }
  if (!isBoundedText(raw.label, 256) || !isFiniteNumber(raw.value)) {
    return { ok: false, reason: 'Invalid slider label or value' };
  }
  if (raw.min !== undefined && !isFiniteNumber(raw.min)) {
    return { ok: false, reason: 'Invalid slider min' };
  }
  if (raw.max !== undefined && !isFiniteNumber(raw.max)) {
    return { ok: false, reason: 'Invalid slider max' };
  }
  if (raw.step !== undefined && (!isFiniteNumber(raw.step) || raw.step <= 0)) {
    return { ok: false, reason: 'Invalid slider step' };
  }
  const minVal = raw.min ?? 0;
  const maxVal = raw.max ?? 100;
  if (maxVal <= minVal) {
    return { ok: false, reason: 'Slider max must exceed min' };
  }
  return {
    ok: true,
    node: {
      kind: 'slider',
      fieldId: raw.fieldId,
      label: raw.label,
      value: raw.value,
      ...(raw.min !== undefined ? { min: raw.min } : {}),
      ...(raw.max !== undefined ? { max: raw.max } : {}),
      ...(raw.step !== undefined ? { step: raw.step } : {}),
      ...(raw.disabled ? { disabled: true } : {}),
      ...(raw.actionId !== undefined ? { actionId: raw.actionId } : {}),
    },
  };
}

function validateLeafExtras(
  raw: Record<string, unknown>
): { ok: true; node: SandboxUiNode } | { ok: false; reason: string } {
  if (raw.kind === 'divider') {
    if (raw.label !== undefined && !isBoundedText(raw.label, 128)) {
      return { ok: false, reason: 'Invalid divider label' };
    }
    return {
      ok: true,
      node: {
        kind: 'divider',
        ...(raw.label !== undefined ? { label: raw.label } : {}),
      },
    };
  }
  if (raw.kind === 'markdown') {
    if (!isBoundedText(raw.text)) {
      return { ok: false, reason: 'Invalid markdown text' };
    }
    return { ok: true, node: { kind: 'markdown', text: raw.text } };
  }
  if (raw.kind === 'image') {
    if (typeof raw.src !== 'string' || !isSafeSandboxImageSrc(raw.src)) {
      return { ok: false, reason: 'Unsafe image src in sandbox UI node' };
    }
    if (!isBoundedText(raw.alt, 256)) {
      return { ok: false, reason: 'Invalid image alt text' };
    }
    if (raw.caption !== undefined && !isBoundedText(raw.caption, 512)) {
      return { ok: false, reason: 'Invalid image caption' };
    }
    if (
      raw.aspect !== undefined &&
      (typeof raw.aspect !== 'string' || !VALID_ASPECTS.has(raw.aspect))
    ) {
      return { ok: false, reason: 'Invalid image aspect ratio' };
    }
    return {
      ok: true,
      node: {
        kind: 'image',
        src: raw.src,
        alt: raw.alt,
        ...(raw.caption !== undefined ? { caption: raw.caption } : {}),
        ...(raw.aspect
          ? { aspect: raw.aspect as 'auto' | 'square' | 'video' }
          : {}),
      },
    };
  }
  const tone = parseTone(raw.tone);
  if (!tone.ok) return { ok: false, reason: 'Invalid icon tone' };
  if (typeof raw.name !== 'string' || !VALID_ICON_NAMES.has(raw.name)) {
    return { ok: false, reason: 'Unsupported icon name' };
  }
  if (raw.label !== undefined && !isBoundedText(raw.label, 128)) {
    return { ok: false, reason: 'Invalid icon label' };
  }
  if (
    raw.size !== undefined &&
    (typeof raw.size !== 'string' || !VALID_ICON_SIZES.has(raw.size))
  ) {
    return { ok: false, reason: 'Invalid icon size' };
  }
  return {
    ok: true,
    node: {
      kind: 'icon',
      name: raw.name as SandboxIconName,
      ...(raw.label !== undefined ? { label: raw.label } : {}),
      ...(tone.tone ? { tone: tone.tone } : {}),
      ...(raw.size ? { size: raw.size as 'xs' | 'sm' | 'md' | 'lg' } : {}),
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
  if (!consumeBudget(budget)) {
    return { ok: false, reason: 'UI node budget exceeded' };
  }
  if (!isRecord(raw) || typeof raw.kind !== 'string') {
    return { ok: false, reason: 'Expected UI node object with kind' };
  }
  if (hasForbiddenKey(raw)) {
    return { ok: false, reason: 'Raw HTML and style fields are forbidden' };
  }
  switch (raw.kind) {
    case 'empty':
      return { ok: true, node: { kind: 'empty' } };
    case 'text':
    case 'badge':
      return validateTextOrBadge(raw);
    case 'stack':
    case 'card':
    case 'row':
    case 'grid':
    case 'details':
      return validateContainerNode(raw, depth, budget);
    case 'keyValue':
      return validateKeyValueNode(raw, budget);
    case 'link':
    case 'button':
      return validateInteractiveNode(raw);
    case 'tabs':
      return validateTabsNode(raw, depth, budget);
    case 'table':
      return validateTableNode(raw, budget);
    case 'metric':
    case 'callout':
      return validateMetricOrCallout(raw);
    case 'progress':
    case 'gauge':
      return validateProgressOrGauge(raw);
    case 'chart':
      return validateChartNode(raw, budget);
    case 'code':
    case 'diff':
      return validateCodeOrDiff(raw, budget);
    case 'list':
    case 'steps':
    case 'timeline':
      return validateListStepsOrTimeline(raw, budget);
    case 'input':
    case 'select':
    case 'toggle':
    case 'slider':
      return validateControlNode(raw, budget);
    case 'divider':
    case 'markdown':
    case 'image':
    case 'icon':
      return validateLeafExtras(raw);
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
