import type {
  ExtensionListing,
  ExtensionPlatform,
  InstallState,
} from './types';

/**
 * The ten card states, in priority order: the first matching condition wins
 * (A22 screens.md §5).
 */
export const CARD_STATES = [
  'revoked',
  'no-access',
  'unsupported',
  'not-installed',
  'faulty',
  'restart-pending',
  'needs-connection',
  'update-available',
  'installed-off',
  'active',
] as const;
export type CardState = (typeof CARD_STATES)[number];

/** The one action a tile and the card header offer for a state. */
export type PrimaryAction =
  | 'remove'
  | 'none'
  | 'install'
  | 'recheck'
  | 'restart'
  | 'connect'
  | 'update'
  | 'enable'
  | 'open';

export type SecondaryAction =
  | 'rollback'
  | 'disable'
  | 'remove'
  | 'diagnostics'
  | 'permissions'
  | 'versions';

const PRIMARY: Record<CardState, PrimaryAction> = {
  revoked: 'remove',
  'no-access': 'none',
  unsupported: 'install',
  'not-installed': 'install',
  faulty: 'recheck',
  'restart-pending': 'restart',
  'needs-connection': 'connect',
  'update-available': 'update',
  'installed-off': 'enable',
  active: 'open',
};

const SECONDARY: Record<CardState, readonly SecondaryAction[]> = {
  revoked: [],
  'no-access': [],
  unsupported: [],
  'not-installed': [],
  faulty: ['rollback', 'disable', 'diagnostics'],
  'restart-pending': [],
  'needs-connection': ['permissions', 'disable'],
  'update-available': ['versions', 'disable'],
  'installed-off': ['remove'],
  active: ['disable', 'versions'],
};

/** Whether the device runs the package; `partial` support still installs. */
export function supportsDevice(
  listing: ExtensionListing,
  device: ExtensionPlatform
): boolean {
  const entry = listing.platforms.find((p) => p.platform === device);
  return entry !== undefined && entry.support !== 'none';
}

/**
 * The state of a card. `state` is null when the profile has no row for the
 * package. Revocation and policy outrank installation: a revoked active
 * release offers removal, never "Open".
 */
export function cardState(
  listing: ExtensionListing,
  state: InstallState | null,
  device: ExtensionPlatform
): CardState {
  if (listing.revocation) return 'revoked';
  if (state && !state.policy.allowed) return 'no-access';
  if (!supportsDevice(listing, device) || !listing.compat.ok)
    return 'unsupported';
  if (!state?.installed) return 'not-installed';
  if (state.health.status === 'failed') return 'faulty';
  if (state.restartPending) return 'restart-pending';
  if (state.missingConnections.length > 0) return 'needs-connection';
  if (!state.enabled) return 'installed-off';
  if (state.update?.compatible) return 'update-available';
  return 'active';
}

export function primaryAction(state: CardState): PrimaryAction {
  return PRIMARY[state];
}

/** `unsupported` shows its Install button disabled, with the reason. */
export function primaryDisabled(state: CardState): boolean {
  return state === 'unsupported' || state === 'no-access';
}

export function secondaryActions(
  state: CardState,
  install: InstallState | null
): SecondaryAction[] {
  return SECONDARY[state].filter(
    (action) => action !== 'rollback' || install?.canRollback === true
  );
}
