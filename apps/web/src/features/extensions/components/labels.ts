import { type TranslationKey, t } from '@app/lib/i18n';
import type {
  CardState,
  PrimaryAction,
  SecondaryAction,
} from '../core/card-state';
import type { ChangeKind, ExtensionPlatform } from '../core/types';

// Key tables, not translated strings: `t` runs where the label renders.

const STATE_KEYS = {
  revoked: 'extensions.stateRevoked',
  'no-access': 'extensions.stateNoAccess',
  unsupported: 'extensions.stateUnsupported',
  'not-installed': 'extensions.stateNotInstalled',
  faulty: 'extensions.stateFaulty',
  'restart-pending': 'extensions.stateRestartPending',
  'needs-connection': 'extensions.stateNeedsConnection',
  'update-available': 'extensions.stateUpdateAvailable',
  'installed-off': 'extensions.stateInstalledOff',
  active: 'extensions.stateActive',
} as const satisfies Record<CardState, TranslationKey>;

export function stateLabel(state: CardState): string {
  return t(STATE_KEYS[state]);
}

const ACTION_KEYS = {
  remove: 'extensions.removeNamed',
  install: 'extensions.installNamed',
  recheck: 'extensions.recheckNamed',
  connect: 'extensions.connectNamed',
  update: 'extensions.updateNamed',
  enable: 'extensions.enableNamed',
  open: 'extensions.openNamed',
} as const satisfies Partial<Record<PrimaryAction, TranslationKey>>;

const ACTION_SHORT_KEYS = {
  remove: 'extensions.remove',
  install: 'extensions.install',
  recheck: 'extensions.recheck',
  restart: 'extensions.restart',
  connect: 'extensions.connect',
  update: 'extensions.update',
  enable: 'extensions.enable',
  open: 'extensions.open',
  none: 'extensions.requestAccess',
} as const satisfies Record<PrimaryAction, TranslationKey>;

/** Visible label of a primary action. */
export function actionLabel(action: PrimaryAction): string {
  return t(ACTION_SHORT_KEYS[action]);
}

/** Accessible name that names the package (S2). */
export function actionName(action: PrimaryAction, name: string): string {
  if (action === 'restart' || action === 'none')
    return t(ACTION_SHORT_KEYS[action]);
  return t(ACTION_KEYS[action], { name });
}

const SECONDARY_KEYS = {
  rollback: 'extensions.rollback',
  disable: 'extensions.disable',
  remove: 'extensions.remove',
  diagnostics: 'extensions.sectionHealth',
  permissions: 'extensions.sectionPermissions',
  versions: 'extensions.sectionVersions',
} as const satisfies Record<SecondaryAction, TranslationKey>;

export function secondaryLabel(action: SecondaryAction): string {
  return t(SECONDARY_KEYS[action]);
}

const PLAN_TITLE_KEYS = {
  install: 'extensions.planInstallTitle',
  enable: 'extensions.planEnableTitle',
  disable: 'extensions.planDisableTitle',
  update: 'extensions.planUpdateTitle',
  rollback: 'extensions.planRollbackTitle',
  remove: 'extensions.planRemoveTitle',
} as const satisfies Record<ChangeKind, TranslationKey>;

export function planTitle(
  kind: ChangeKind,
  name: string,
  profile: string
): string {
  return t(PLAN_TITLE_KEYS[kind], { name, profile });
}

const CONFIRM_KEYS = {
  install: 'extensions.confirmInstall',
  enable: 'extensions.confirmEnable',
  disable: 'extensions.confirmDisable',
  update: 'extensions.confirmUpdate',
  rollback: 'extensions.confirmRollback',
  remove: 'extensions.confirmRemove',
} as const satisfies Record<ChangeKind, TranslationKey>;

export function confirmLabel(kind: ChangeKind): string {
  return t(CONFIRM_KEYS[kind]);
}

const RESULT_KEYS = {
  install: 'extensions.resultInstalled',
  enable: 'extensions.resultEnabled',
  disable: 'extensions.resultDisabled',
  update: 'extensions.resultUpdated',
  rollback: 'extensions.resultRolledBack',
  remove: 'extensions.resultRemoved',
} as const satisfies Record<ChangeKind, TranslationKey>;

export function resultLabel(
  kind: ChangeKind,
  name: string,
  version: string
): string {
  return t(RESULT_KEYS[kind], { name, version });
}

const PLATFORM_KEYS = {
  web: 'extensions.platformWeb',
  macos: 'extensions.platformMacos',
  windows: 'extensions.platformWindows',
  linux: 'extensions.platformLinux',
  ios: 'extensions.platformIos',
  android: 'extensions.platformAndroid',
} as const satisfies Record<ExtensionPlatform, TranslationKey>;

export function platformLabel(platform: ExtensionPlatform): string {
  return t(PLATFORM_KEYS[platform]);
}

const ERROR_KEYS: Record<string, TranslationKey> = {
  forbidden: 'extensions.error_forbidden',
  not_found: 'extensions.error_not_found',
  policy_denied: 'extensions.error_policy_denied',
  consent_missing: 'extensions.error_consent_missing',
  program_cannot_consent: 'extensions.error_program_cannot_consent',
  plan_stale: 'extensions.error_plan_stale',
  plan_expired: 'extensions.error_plan_expired',
  release_revoked: 'extensions.error_release_revoked',
  release_not_bundled: 'extensions.error_release_not_bundled',
  platform_unsupported: 'extensions.error_platform_unsupported',
  rox_too_old: 'extensions.error_rox_too_old',
  has_dependents: 'extensions.error_has_dependents',
  no_previous_version: 'extensions.error_no_previous_version',
  operation_in_progress: 'extensions.error_operation_in_progress',
  not_installed: 'extensions.error_not_installed',
  unknown_package: 'extensions.error_unknown_package',
  activation_failed: 'extensions.error_activation_failed',
  health_check_failed: 'extensions.error_health_check_failed',
  restore_failed: 'extensions.error_restore_failed',
  idempotency_key_reused: 'extensions.error_idempotency_key_reused',
  bot_limit_reached: 'extensions.error_bot_limit_reached',
  unreachable: 'extensions.error_unreachable',
  invalid_response: 'extensions.error_invalid_response',
};

/** A sentence for a contract error code; unknown codes read generically. */
export function errorText(code: string | undefined): string {
  return t((code && ERROR_KEYS[code]) || 'extensions.error_unknown');
}
