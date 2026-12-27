// Client state and protected-surface pre-filter for `rox.computer-control` (D24).
// Hard deny-lists aligned with `crates/ai/teammates/roxd/src/executor/desktop_cua.rs`
// and `crates/extensions/extension_packages/src/computer_control/policy.rs`.

import type { Host } from '@rox-one/extension-sdk';

export const LEASE_STORAGE_KEY = 'cua/active-lease';
export const REVOCATION_GEN_KEY = 'cua/revocation-generation';
export const ALLOWLIST_STORAGE_KEY = 'cua/allowlist';
export const AUDIT_STORAGE_KEY = 'cua/audit-log';

export const MAX_SNAPSHOT_LONGEST_SIDE_PX = 1568;
export const MAX_PREVIEW_BASE64_CHARS = 700_000;

export interface ActiveLeaseState {
  readonly leaseId: string;
  readonly windowId: string;
  readonly appOwner: string;
  readonly generation: number;
  readonly expiresAtMs: number;
  readonly revoked: boolean;
}

export interface WindowCandidate {
  readonly id: string;
  readonly owner: string;
  readonly title: string;
}

export interface WindowCapturePreview {
  readonly width: number;
  readonly height: number;
  readonly mime: string;
  readonly dataBase64: string;
  readonly blackedOutCount?: number;
}

export interface AuditLogEntry {
  readonly operationId: string;
  readonly action: string;
  readonly outcome: string;
  readonly detailCode: string;
  readonly timestampMs?: number;
}

export type ProtectionCategory =
  | 'password_manager'
  | 'login_or_lock'
  | 'consent_or_system'
  | 'extra_blocked';

export type ProtectionResult =
  | { readonly allowed: true }
  | {
      readonly allowed: false;
      readonly category: ProtectionCategory;
      readonly ruleId: string;
    };

const PASSWORD_MANAGER_OWNERS: readonly string[] = [
  'com.macro.passwords',
  'com.rox.passwords',
  'com.apple.passwords',
  'com.apple.keychainaccess',
  'com.1password',
  'com.1password.1password',
  'com.agilebits.onepassword',
  'com.agilebits.onepassword7',
  'com.bitwarden',
  'com.bitwarden.desktop',
  'com.lastpass',
  'com.lastpass.lastpass',
  'com.dashlane',
  'com.dashlane.dashlanephonefinal',
  'org.keepassxc',
  'org.keepassxc.keepassxc',
  'me.proton.pass.electron',
  'com.nordpass.macos.beta',
  '1password.exe',
  'bitwarden.exe',
  'keepass.exe',
  'keepassxc.exe',
  'dashlane.exe',
  'lastpass.exe',
  'nordpass.exe',
  'protonpass.exe',
];

const LOGIN_LOCK_OWNERS: readonly string[] = [
  'com.apple.loginwindow',
  'com.apple.securityagent',
  'com.apple.coreservicesuiagent',
  'com.apple.localauthentication.uiagent',
  'com.apple.screensaver',
  'com.apple.screensaver.engine',
  'com.apple.authenticationservices',
  'org.freedesktop.policykit',
  'org.gnome.shell.lock',
  'gdm-session-worker',
  'sddm-greeter',
  'logonui.exe',
  'credentialuibroker.exe',
  'lockapp.exe',
  'winlogon',
];

const CONSENT_SYSTEM_OWNERS: readonly string[] = [
  'rox-process-tree',
  'rox-extension-consent',
  'rox-tool-approval',
  'com.macro.consent',
  'com.apple.usernotificationcenter',
  'com.apple.systempreferences',
  'com.apple.passwords-settings.extension',
  'consent.exe',
  'systemsettings.exe',
];

const PASSWORD_TITLE_PATTERNS: readonly string[] = [
  'passwords',
  'keychain',
  '1password',
  'bitwarden',
  'keepass',
  'secret vault',
  'пароли',
];

const LOGIN_TITLE_PATTERNS: readonly string[] = [
  'login',
  'log in',
  'sign in',
  'lock screen',
  'screen lock',
  'touch id',
  'authenticate',
  'authorization required',
  'sudo',
  'вход в систему',
];

const CONSENT_TITLE_PATTERNS: readonly string[] = [
  'rox consent',
  'extension consent',
  'extension permission',
  'approve tool',
  'grant permission',
  'tool approval',
  'подтверждение разрешения',
  'согласие на расширение',
];

export function parseExtraProtectedApps(raw: string): string[] {
  return raw
    .split(',')
    .map((s) => s.trim().toLowerCase())
    .filter((s) => s.length > 0);
}

/** Classifies whether an app owner or bundle id is hard-denied. */
export function classifyOwnerProtection(
  owner: string,
  extraApps: readonly string[] = []
): ProtectionResult {
  const lower = owner.trim().toLowerCase();
  if (PASSWORD_MANAGER_OWNERS.some((p) => lower.includes(p))) {
    return {
      allowed: false,
      category: 'password_manager',
      ruleId: 'roxd-hard-deny-password',
    };
  }
  if (LOGIN_LOCK_OWNERS.some((p) => lower.includes(p))) {
    return {
      allowed: false,
      category: 'login_or_lock',
      ruleId: 'roxd-hard-deny-login',
    };
  }
  if (
    CONSENT_SYSTEM_OWNERS.some((p) => lower.includes(p)) ||
    lower.startsWith('windows.immersivecontrolpanel')
  ) {
    return {
      allowed: false,
      category: 'consent_or_system',
      ruleId: 'roxd-hard-deny-consent',
    };
  }
  if (
    extraApps.some((entry) => entry.length > 0 && entry.toLowerCase() === lower)
  ) {
    return {
      allowed: false,
      category: 'extra_blocked',
      ruleId: 'org-extra',
    };
  }
  return { allowed: true };
}

/** Evaluates bundle ID and window title against the immutable `roxd` hard deny-list. */
export function classifyWindowProtection(
  win: WindowCandidate,
  extraApps: readonly string[] = []
): ProtectionResult {
  const ownerCheck = classifyOwnerProtection(win.owner, extraApps);
  if (!ownerCheck.allowed) return ownerCheck;

  const titleLower = win.title.toLowerCase();
  if (PASSWORD_TITLE_PATTERNS.some((pat) => titleLower.includes(pat))) {
    return {
      allowed: false,
      category: 'password_manager',
      ruleId: 'roxd-hard-deny-title-password',
    };
  }
  if (LOGIN_TITLE_PATTERNS.some((pat) => titleLower.includes(pat))) {
    return {
      allowed: false,
      category: 'login_or_lock',
      ruleId: 'roxd-hard-deny-title-login',
    };
  }
  if (CONSENT_TITLE_PATTERNS.some((pat) => titleLower.includes(pat))) {
    return {
      allowed: false,
      category: 'consent_or_system',
      ruleId: 'roxd-hard-deny-title-consent',
    };
  }
  return { allowed: true };
}

/** Excludes Passwords, sign-in screens, Rox consent dialogs and org-blocked apps from the picker. */
export function isProtectedOwner(
  owner: string,
  extraApps: readonly string[] = []
): boolean {
  return !classifyOwnerProtection(owner, extraApps).allowed;
}

export function filterPickableWindows(
  candidates: readonly WindowCandidate[],
  extraApps: readonly string[] = [],
  allowlist: readonly string[] = []
): WindowCandidate[] {
  const normalizedAllowlist = allowlist
    .map((entry) => entry.trim().toLowerCase())
    .filter((entry) => entry.length > 0);
  return candidates.filter((w) => {
    if (!classifyWindowProtection(w, extraApps).allowed) return false;
    if (normalizedAllowlist.length === 0) return true;
    const ownerLower = w.owner.toLowerCase();
    return normalizedAllowlist.some((allowed) => ownerLower === allowed);
  });
}

export function countHardDeniedWindows(
  candidates: readonly WindowCandidate[],
  extraApps: readonly string[] = []
): number {
  return candidates.filter(
    (w) => !classifyWindowProtection(w, extraApps).allowed
  ).length;
}

/** Strict PNG/JPEG base64 guard for rendering a window snapshot preview safely. */
export function safeWindowSnapshotSrc(
  capture: WindowCapturePreview | undefined
): string | undefined {
  if (!capture) return undefined;
  if (
    capture.width > MAX_SNAPSHOT_LONGEST_SIDE_PX ||
    capture.height > MAX_SNAPSHOT_LONGEST_SIDE_PX
  ) {
    return undefined;
  }
  if (capture.mime !== 'image/png' && capture.mime !== 'image/jpeg') {
    return undefined;
  }
  if (
    capture.dataBase64.length === 0 ||
    capture.dataBase64.length > MAX_PREVIEW_BASE64_CHARS
  ) {
    return undefined;
  }
  if (!/^[A-Za-z0-9+/=]+$/.test(capture.dataBase64)) return undefined;
  return `data:${capture.mime};base64,${capture.dataBase64}`;
}

export async function loadAllowlist(host: Host): Promise<string[]> {
  const stored = await host.storage.get<string[]>(ALLOWLIST_STORAGE_KEY);
  return Array.isArray(stored?.value) ? stored.value : [];
}

export async function saveAllowlist(
  host: Host,
  entries: readonly string[]
): Promise<string[]> {
  const safe = entries
    .map((entry) => entry.trim())
    .filter((entry) => entry.length > 0 && !isProtectedOwner(entry));
  await host.storage.set(ALLOWLIST_STORAGE_KEY, [...new Set(safe)]);
  return [...new Set(safe)];
}

export async function loadAuditLog(host: Host): Promise<AuditLogEntry[]> {
  const stored = await host.storage.get<AuditLogEntry[]>(AUDIT_STORAGE_KEY);
  return Array.isArray(stored?.value) ? stored.value : [];
}

export async function revokeActiveLease(host: Host): Promise<number> {
  const currentGen =
    (await host.storage.get<number>(REVOCATION_GEN_KEY))?.value ?? 1;
  const nextGen = currentGen + 1;
  await host.storage.set(REVOCATION_GEN_KEY, nextGen);
  await host.storage.delete(LEASE_STORAGE_KEY);
  host.log.info('cua_revoked', { generation: nextGen });
  host.ui.toast('error_lease_revoked');
  return nextGen;
}

export async function clearAllProfileData(host: Host): Promise<void> {
  const keys = await host.storage.list({ prefix: 'cua/' });
  for (const key of keys) {
    await host.storage.delete(key);
  }
}
