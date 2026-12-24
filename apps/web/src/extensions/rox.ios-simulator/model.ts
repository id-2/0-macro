import { createSignal } from 'solid-js';

export type SimulatorAppearance = 'light' | 'dark';
export type SimulatorOrientation =
  | 'portrait'
  | 'landscape-left'
  | 'landscape-right'
  | 'upside-down';
export type SimulatorActionKind =
  | 'tap'
  | 'swipe'
  | 'type'
  | 'home'
  | 'rotate'
  | 'appearance'
  | 'screenshot';
export type AuditActor = 'human' | 'agent';
export type AuditOutcome = 'recorded' | 'refused' | 'unavailable';

export interface SimulatorDevicePreset {
  readonly udid: string;
  readonly label: string;
}

export interface SimulatorAuditEntry {
  readonly sequence: number;
  readonly udid: string;
  readonly actor: AuditActor;
  readonly kind: SimulatorActionKind;
  readonly outcome: AuditOutcome;
  readonly detail: string;
}

export interface ValidationResult<T> {
  readonly ok: boolean;
  readonly value?: T;
  readonly errorKey?: string;
}

const UDID_REGEX =
  /^[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}$/;
const MAX_AUDIT_ENTRIES = 100;

export function validateSimulatorUdid(raw: string): ValidationResult<string> {
  const trimmed = raw.trim();
  if (!UDID_REGEX.test(trimmed)) {
    return { ok: false, errorKey: 'error_invalid_udid' };
  }
  return { ok: true, value: trimmed.toUpperCase() };
}

export interface IosSimulatorState {
  readonly attachedUdid: string | undefined;
  readonly appearance: SimulatorAppearance;
  readonly orientation: SimulatorOrientation;
  readonly humanTakeover: boolean;
  readonly auditLog: readonly SimulatorAuditEntry[];
}

const initialState: IosSimulatorState = {
  attachedUdid: undefined,
  appearance: 'light',
  orientation: 'portrait',
  humanTakeover: false,
  auditLog: [],
};

const [simState, setSimState] = createSignal<IosSimulatorState>(initialState);
let auditSeq = 0;

export function getIosSimState(): IosSimulatorState {
  return simState();
}

export function resetIosSimState(): void {
  auditSeq = 0;
  setSimState(initialState);
}

export function setHumanTakeover(locked: boolean): void {
  setSimState((prev) => ({ ...prev, humanTakeover: locked }));
}

export function setSimAppearance(appearance: SimulatorAppearance): void {
  setSimState((prev) => ({ ...prev, appearance }));
}

export function setSimOrientation(orientation: SimulatorOrientation): void {
  setSimState((prev) => ({ ...prev, orientation }));
}

export function attachSimulatorUdid(raw: string): ValidationResult<string> {
  const checked = validateSimulatorUdid(raw);
  if (!checked.ok || !checked.value) {
    return checked;
  }
  setSimState((prev) => ({ ...prev, attachedUdid: checked.value }));
  return checked;
}

function appendAudit(
  udid: string,
  actor: AuditActor,
  kind: SimulatorActionKind,
  outcome: AuditOutcome,
  detail: string
): void {
  auditSeq += 1;
  const entry: SimulatorAuditEntry = {
    sequence: auditSeq,
    udid,
    actor,
    kind,
    outcome,
    detail,
  };
  setSimState((prev) => ({
    ...prev,
    auditLog: [entry, ...prev.auditLog].slice(0, MAX_AUDIT_ENTRIES),
  }));
}

export function dispatchSimulatorActionFailClosed(
  rawUdid: string,
  actor: AuditActor,
  kind: SimulatorActionKind
): ValidationResult<SimulatorAuditEntry> {
  const checked = validateSimulatorUdid(rawUdid);
  if (!checked.ok || !checked.value) {
    return { ok: false, errorKey: 'error_invalid_udid' };
  }
  if (actor === 'agent' && simState().humanTakeover) {
    appendAudit(checked.value, actor, kind, 'refused', 'human_takeover_active');
    return { ok: false, errorKey: 'error_human_takeover_active' };
  }
  appendAudit(
    checked.value,
    actor,
    kind,
    'unavailable',
    'executor_unavailable'
  );
  return { ok: false, errorKey: 'error_executor_unavailable' };
}
