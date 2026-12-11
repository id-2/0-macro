// Client state & protected-surface pre-filter for `rox.computer-control` (D24).

import type { Host } from '@macro-inc/extension-sdk';

export const LEASE_STORAGE_KEY = 'cua/active-lease';
export const REVOCATION_GEN_KEY = 'cua/revocation-generation';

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

const PROTECTED_OWNERS = new Set([
  'rox-process-tree',
  'com.apple.loginwindow',
  'com.apple.SecurityAgent',
  'com.apple.LocalAuthentication.UIAgent',
  'com.apple.ScreenSaver.Engine',
  'com.apple.UserNotificationCenter',
  'com.apple.systempreferences',
  'com.apple.Passwords-Settings.extension',
  'com.apple.Passwords',
  'com.apple.keychainaccess',
  'com.1password.1password',
  'com.agilebits.onepassword7',
  'com.bitwarden.desktop',
  'com.lastpass.LastPass',
  'com.dashlane.dashlanephonefinal',
  'org.keepassxc.keepassxc',
  'me.proton.pass.electron',
  'com.nordpass.macos.beta',
  'logonui.exe',
  'consent.exe',
  'credentialuibroker.exe',
  'lockapp.exe',
  'winlogon',
  'systemsettings.exe',
  '1password.exe',
  'bitwarden.exe',
  'keepass.exe',
  'keepassxc.exe',
  'dashlane.exe',
  'lastpass.exe',
  'nordpass.exe',
  'protonpass.exe',
]);

export function parseExtraProtectedApps(raw: string): string[] {
  return raw
    .split(',')
    .map((s) => s.trim().toLowerCase())
    .filter((s) => s.length > 0);
}

/** Excludes Passwords, sign-in screens, Rox consent dialogs and org-blocked apps from the picker. */
export function isProtectedOwner(
  owner: string,
  extraApps: readonly string[] = []
): boolean {
  const lower = owner.toLowerCase();
  if (PROTECTED_OWNERS.has(owner) || PROTECTED_OWNERS.has(lower)) return true;
  if (lower.startsWith('windows.immersivecontrolpanel')) return true;
  return extraApps.includes(lower);
}

export function filterPickableWindows(
  candidates: readonly WindowCandidate[],
  extraApps: readonly string[] = []
): WindowCandidate[] {
  return candidates.filter((w) => !isProtectedOwner(w.owner, extraApps));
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
