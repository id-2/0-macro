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
  version: string;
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
    version: state?.activeVersion ?? listing.version,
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
