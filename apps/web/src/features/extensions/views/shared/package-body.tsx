import {
  ExtensionSettingsPages,
  useHasExtensionSettingsPages,
} from '@app/lib/extension-host/views/extension-settings-pages';
import { t } from '@app/lib/i18n';
import { Show } from 'solid-js';
import { errorText } from '../../components/labels';
import {
  Capabilities,
  ContributionToggles,
  Dependencies,
  Diagnostics,
  Section,
  SourceInfo,
  VersionList,
  WhatItDoes,
} from '../../components/package-sections';
import { PermissionList } from '../../components/permission-list';
import type { ExtensionCardModel, PermissionRow } from '../../core/card-model';
import type { ContributionToggle, ExtensionDetails } from '../../core/types';
import type { RevokeFlow } from '../../primitives/revoke';

/**
 * The card's sections, top to bottom (A22 §3.4). Banners for revoked,
 * blocked and unsupported packages come first, before any action button
 * (D1, S5); the views place the action buttons after this region's banner.
 */
export function PackageBanner(props: { card: ExtensionCardModel }) {
  return (
    <>
      <Show when={props.card.state === 'revoked'}>
        <p role="alert" class="rounded-md border border-edge-muted p-3 text-sm">
          {t('extensions.revokedBanner', {
            reason: props.card.blockedReason ?? '',
          })}
        </p>
      </Show>
      <Show when={props.card.state === 'no-access'}>
        <p class="rounded-md border border-edge-muted p-3 text-sm">
          {t('extensions.policyBlocked')}
        </p>
      </Show>
      <Show when={props.card.state === 'unsupported'}>
        <p
          id={`unsupported-${props.card.id}`}
          class="rounded-md border border-edge-muted p-3 text-sm"
        >
          {props.card.blockedReason
            ? t('extensions.unsupportedBanner', {
                reason: props.card.blockedReason,
              })
            : t('extensions.unsupportedNoReason')}
        </p>
      </Show>
    </>
  );
}

export function PackageSections(props: {
  details: ExtensionDetails;
  card: ExtensionCardModel;
  permissions: PermissionRow[];
  language: string;
  revoke: RevokeFlow;
  checking: boolean;
  suspended?: boolean;
  contributionToggles?: ContributionToggle[];
  busyContributionId?: string;
  onToggleContribution?: (contributionId: string, disabled: boolean) => void;
  onRollback: () => void;
  onRecheck: () => void;
  onResume?: () => void;
}) {
  const state = () => props.details.state;
  const installed = () => state()?.installed === true;
  // Pages exist only while the package is enabled in the profile the
  // sessions use (the host follows that set, not the URL's profile).
  const hasSettings = useHasExtensionSettingsPages(
    () => props.details.listing.id
  );
  return (
    <div class="flex flex-col gap-4">
      <WhatItDoes listing={props.details.listing} language={props.language} />
      <Capabilities listing={props.details.listing} language={props.language} />
      <Section id="permissions" title={t('extensions.sectionPermissions')}>
        <p class="text-xs text-ink-muted">{t('extensions.permissionsHint')}</p>
        <PermissionList
          rows={props.permissions}
          language={props.language}
          packageName={props.card.name}
          onRevoke={installed() ? (c) => props.revoke.ask(c) : undefined}
        />
        <Show when={props.revoke.state().t === 'revoked'}>
          <p role="status" class="text-sm text-ink">
            {t('extensions.revokeDone')}
          </p>
        </Show>
        <Show
          when={(() => {
            const current = props.revoke.state();
            return current.t === 'failed' ? current : undefined;
          })()}
        >
          {(failed) => (
            <p role="alert" class="text-sm text-failure">
              {t('extensions.revokeFailed', {
                reason: errorText(failed().failure.code),
              })}
            </p>
          )}
        </Show>
      </Section>
      <Show when={installed() && hasSettings()}>
        <Section id="settings" title={t('extensions.sectionSettings')}>
          <ExtensionSettingsPages packageId={props.details.listing.id} />
        </Section>
      </Show>
      <Show
        when={
          installed() &&
          props.onToggleContribution &&
          (props.contributionToggles ?? []).length > 0
        }
      >
        <ContributionToggles
          toggles={props.contributionToggles ?? []}
          busyId={props.busyContributionId}
          onToggle={(id, disabled) =>
            props.onToggleContribution?.(id, disabled)
          }
        />
      </Show>
      <Dependencies listing={props.details.listing} language={props.language} />
      <VersionList
        releases={props.details.releases}
        activeVersion={state()?.activeVersion ?? null}
        language={props.language}
        rollbackVersion={
          state()?.canRollback
            ? (state()?.previousVersion ?? undefined)
            : undefined
        }
        onRollback={props.onRollback}
      />
      <SourceInfo details={props.details} />
      <Show when={installed() && state()}>
        {(current) => (
          <Diagnostics
            state={current()}
            language={props.language}
            checking={props.checking}
            suspended={props.suspended}
            onRecheck={props.onRecheck}
            onResume={props.onResume}
          />
        )}
      </Show>
    </div>
  );
}
