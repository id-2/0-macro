import { t } from '@app/lib/i18n';
import ArrowCounterClockwise from '@icon/system/regular/arrow-counter-clockwise.svg';
import LockIcon from '@icon/system/regular/lock.svg';
import PlusIcon from '@icon/system/regular/plus.svg';
import UsersThreeIcon from '@icon/system/regular/users-three.svg';
import { type EmptyStateAction, EmptyStatePanel } from '@ui';
import { match } from 'ts-pattern';
import type { VaultBlock } from '../core/types';

/**
 * Passwords with no vault to show: one panel per reason, each with its own
 * text and next step. No wording says whether a vault or an item exists, so a
 * refused account learns nothing about other people's records: a vault that
 * is missing and a vault that is not the viewer's are the same `noVault` panel.
 *
 * An account without a team can create one here (the host opens the team
 * creation dialog of team settings) or open team settings to accept an
 * invitation; nothing here creates a vault. A refused viewer gets a retry and
 * team settings, where the team's admins are listed. Every other reason offers
 * a retry. An action shows only when the host handles it.
 */
export function VaultBlockedState(props: {
  reason: VaultBlock;
  onRetry?: () => void;
  onCreateTeam?: () => void;
  onOpenTeamSettings?: () => void;
}) {
  const copy = () =>
    match(props.reason)
      .with('noTeam', () => ({
        title: t('passwords.noTeamTitle'),
        body: t('passwords.noTeamBody'),
      }))
      .with('noVault', () => ({
        title: t('passwords.noVaultTitle'),
        body: t('passwords.noVaultBody'),
      }))
      .with('providerUnavailable', () => ({
        title: t('passwords.providerUnavailableTitle'),
        body: t('passwords.providerUnavailableBody'),
      }))
      .with('unreachable', () => ({
        title: t('passwords.unreachable'),
        body: undefined,
      }))
      .with('failed', () => ({
        title: t('passwords.loadFailedTitle'),
        body: t('passwords.loadFailedBody'),
      }))
      .exhaustive();

  const retry = (): EmptyStateAction | undefined =>
    props.onRetry && {
      label: t('passwords.retry'),
      icon: ArrowCounterClockwise,
      onClick: props.onRetry,
    };

  // The same words as the create action of team settings: it is that action.
  const createTeam = (): EmptyStateAction | undefined =>
    props.onCreateTeam && {
      label: t('settingsNav.createTeam'),
      icon: PlusIcon,
      onClick: props.onCreateTeam,
    };

  const teamSettings = (): EmptyStateAction | undefined =>
    props.onOpenTeamSettings && {
      label: t('passwords.openTeamSettings'),
      icon: UsersThreeIcon,
      onClick: props.onOpenTeamSettings,
    };

  const primaryAction = () =>
    props.reason === 'noTeam' ? (createTeam() ?? teamSettings()) : retry();

  const secondaryAction = () =>
    match(props.reason)
      .with('noTeam', () => (createTeam() ? teamSettings() : undefined))
      .with('noVault', () => teamSettings())
      .otherwise(() => undefined);

  return (
    <EmptyStatePanel
      centered
      class="touch:pb-[calc(var(--mobile-content-inset-bottom,0px)+2rem)]"
      graphic={LockIcon}
      graphicClass="size-6 text-ink-extra-muted"
      title={copy().title}
      description={copy().body}
      primaryAction={primaryAction()}
      secondaryAction={secondaryAction()}
    />
  );
}
