import {
  type CardState,
  cardState,
  type PrimaryAction,
  primaryAction,
  primaryDisabled,
  type SecondaryAction,
  secondaryActions,
} from './card-state';
import { pickText } from './localized';
import {
  CHANGE_KINDS,
  type ChangeKind,
  type ExtensionPlatform,
  type ExtensionSummary,
  type PermissionGrant,
  type PermissionSpec,
} from './types';

/** What a tile or a card header shows, already in the interface language. */
export type ExtensionCardModel = {
  id: string;
  name: string;
  task: string;
  categories: string[];
  version: string;
  /** Set when the installed release is older than the catalog's. */
  availableVersion?: string;
  publisher: string;
  state: CardState;
  primary: PrimaryAction;
  primaryDisabled: boolean;
  secondary: SecondaryAction[];
  /** Why the package cannot run here; shown before the disabled button. */
  blockedReason?: string;
};

export function toCardModel(
  summary: ExtensionSummary,
  language: string,
  device: ExtensionPlatform
): ExtensionCardModel {
  const { listing, state } = summary;
  const card = cardState(listing, state, device);
  return {
    id: listing.id,
    name: pickText(listing.displayName, language),
    task: pickText(listing.task, language),
    categories: listing.categories,
    version: state?.activeVersion ?? listing.version,
    availableVersion: state?.update?.version,
    publisher: listing.publisher.name,
    state: card,
    primary: primaryAction(card),
    primaryDisabled: primaryDisabled(card),
    secondary: secondaryActions(card, state),
    blockedReason: blockedReason(summary, language, device, card),
  };
}

function blockedReason(
  summary: ExtensionSummary,
  language: string,
  device: ExtensionPlatform,
  card: CardState
): string | undefined {
  const { listing, state } = summary;
  if (card === 'revoked' && listing.revocation)
    return pickText(listing.revocation.reason, language);
  if (card === 'no-access' && state?.policy.reason)
    return pickText(state.policy.reason, language);
  if (card !== 'unsupported') return undefined;
  if (!listing.compat.ok && listing.compat.reason)
    return pickText(listing.compat.reason, language);
  const note = listing.platforms.find((p) => p.platform === device)?.note;
  return note ? pickText(note, language) : undefined;
}

export type ProfileComposition = {
  active: number;
  off: number;
  updates: number;
  /** Failed, blocked, revoked, or waiting for a connection or a restart. */
  attention: number;
};

/** How many of a profile's extensions run, are off, or need the person. */
export function profileComposition(
  cards: readonly ExtensionCardModel[]
): ProfileComposition {
  const total = { active: 0, off: 0, updates: 0, attention: 0 };
  for (const card of cards) {
    if (card.availableVersion) total.updates += 1;
    if (card.state === 'active' || card.state === 'update-available')
      total.active += 1;
    else if (card.state === 'installed-off') total.off += 1;
    else if (card.state !== 'not-installed') total.attention += 1;
  }
  return total;
}

/** The change a primary action plans; `open`, `restart` and the like plan none. */
export function changeForAction(
  action: PrimaryAction | SecondaryAction
): ChangeKind | undefined {
  return isChangeKind(action) ? action : undefined;
}

function isChangeKind(value: string): value is ChangeKind {
  return (CHANGE_KINDS as readonly string[]).includes(value);
}

export type PermissionRow = {
  spec: PermissionSpec;
  status: PermissionGrant['status'] | 'not-granted';
};

/** Each declared permission with its grant in the profile. */
export function permissionRows(
  permissions: PermissionSpec[],
  grants: PermissionGrant[]
): PermissionRow[] {
  return permissions.map((spec) => {
    const grant = grants.find(
      (g) => g.capability === spec.capability && g.scope === spec.scope
    );
    return { spec, status: grant?.status ?? 'not-granted' };
  });
}
