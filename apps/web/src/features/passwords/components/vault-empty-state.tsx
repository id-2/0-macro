import { t } from '@app/lib/i18n';
import FunnelIcon from '@icon/system/regular/funnel.svg';
import LockIcon from '@icon/system/regular/lock.svg';
import MagnifyingGlassIcon from '@icon/system/regular/magnifying-glass.svg';
import PlusIcon from '@icon/system/regular/plus.svg';
import TrayArrowDownIcon from '@icon/system/regular/tray-arrow-down.svg';
import { type EmptyStateAction, EmptyStatePanel } from '@ui';
import { match } from 'ts-pattern';
import type { VaultEmptyReason } from '../core/empty-reason';
import type { PasswordKind } from '../core/types';

/**
 * One panel per reason, each with the step that leads out of it: only an
 * empty vault offers importing, and a narrowed list offers to widen it.
 */
export function VaultEmptyState(props: {
  reason: VaultEmptyReason;
  /** A personal vault has no one to share with. */
  personal?: boolean;
  onCreate: (kind: PasswordKind) => void;
  onImport: () => void;
  onClearSearch: () => void;
  onClearKinds: () => void;
  onShowAll: () => void;
}) {
  const create = (): EmptyStateAction => ({
    label: t('passwords.emptyVaultCreate'),
    icon: PlusIcon,
    onClick: () => props.onCreate('login'),
  });
  const showAll = (): EmptyStateAction => ({
    label: t('passwords.showAll'),
    onClick: props.onShowAll,
  });
  const copy = () =>
    match(props.reason)
      .with('vault', () => ({
        icon: LockIcon,
        title: t('passwords.emptyVault'),
        body: t('passwords.emptyVaultHint'),
        primary: create(),
        secondary: {
          label: t('passwords.emptyVaultImport'),
          icon: TrayArrowDownIcon,
          onClick: props.onImport,
        },
      }))
      .with('search', () => ({
        icon: MagnifyingGlassIcon,
        title: t('passwords.noResults'),
        body: t('passwords.noResultsHint'),
        primary: {
          label: t('passwords.clearSearch'),
          onClick: props.onClearSearch,
        },
        secondary: undefined,
      }))
      .with('kinds', () => ({
        icon: FunnelIcon,
        title: t('passwords.noKindMatches'),
        body: t('passwords.noKindMatchesHint'),
        primary: {
          label: t('passwords.clearKinds'),
          onClick: props.onClearKinds,
        },
        secondary: undefined,
      }))
      .with('folder', () => ({
        icon: LockIcon,
        title: t('passwords.emptyFolder'),
        body: t('passwords.emptyFolderHint'),
        primary: create(),
        secondary: showAll(),
      }))
      .with('favorites', () => ({
        icon: LockIcon,
        title: t('passwords.emptyFavorites'),
        body: t('passwords.emptyFavoritesHint'),
        primary: showAll(),
        secondary: undefined,
      }))
      .with('recent', () => ({
        icon: LockIcon,
        title: t('passwords.emptyRecent'),
        body: t('passwords.emptyRecentHint'),
        primary: showAll(),
        secondary: undefined,
      }))
      .with('shared', () => ({
        icon: LockIcon,
        title: t('passwords.emptyShared'),
        body: props.personal
          ? t('passwords.personalNoSharing')
          : t('passwords.emptySharedHint'),
        primary: showAll(),
        secondary: undefined,
      }))
      .exhaustive();
  return (
    <EmptyStatePanel
      centered
      graphic={copy().icon}
      graphicClass="size-6 text-ink-extra-muted"
      title={copy().title}
      description={copy().body}
      primaryAction={copy().primary}
      secondaryAction={copy().secondary}
    />
  );
}
