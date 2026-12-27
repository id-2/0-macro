import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import {
  getLinkShareScope,
  LINK_SHARE_SCOPE_OPTIONS,
  type LinkShareScope,
  NO_LINK_SHARE,
} from '@core/component/TopBar/linkShare';
import { getWebOrigin } from '@core/util/webOrigin';
import CheckIcon from '@icon/system/regular/check.svg';
import CopyIcon from '@icon/system/regular/copy.svg';
import TrashIcon from '@icon/system/regular/trash.svg';
import XIcon from '@icon/system/regular/x.svg';
import {
  useDeleteTeamMutation,
  usePatchTeamMutation,
} from '@queries/team/teams';
import type { Team as TeamSummary } from '@service-auth/generated/schemas/team';
import { Button, CopyButton, cn, Dialog, Panel, Tabs, Tooltip } from '@ui';
import { Spinner } from '@ui/components/Spinner';
import { createSignal, Show } from 'solid-js';
import { match } from 'ts-pattern';
import { SettingsSelect } from './components/settings-select';
import {
  SettingsCard,
  SettingsPage,
  SettingsRow,
  SettingsSection,
} from './primitives';
import {
  TEAM_NAME_MAX_LENGTH,
  teamNameIssue,
  teamNameSchema,
  useTeamViewer,
} from './Team';
import { TeamAccountManagers } from './TeamAccountManagers';
import {
  buildTeamTaskAutolinkTargetUrl,
  getTeamSlugError,
  normalizeTeamSlugInput,
} from './teamSlug';
import { TeamBotLimits } from './views/team-bot-limits';

/** Disabled field shown to non-owners, with a tooltip explaining why it's locked.
 *  The muted look comes from `settings-input`'s `:disabled` styling. */
function ReadOnlyField(props: { value: string; tooltip: string }) {
  return (
    <Tooltip label={props.tooltip} placement="top">
      <input
        type="text"
        value={props.value}
        disabled
        class="settings-input w-56 mobile:w-32"
      />
    </Tooltip>
  );
}

/** The Save / Cancel cluster shown while an inline field has unsaved changes. */
function SaveCancelButtons(props: {
  onSave: () => void;
  onCancel: () => void;
  saveDisabled?: boolean;
  pending?: boolean;
}) {
  return (
    <div class="flex items-center gap-1 shrink-0">
      <Tooltip label={t('settingsTeam.save')}>
        <Button
          variant="primary"
          size="icon-sm"
          disabled={props.saveDisabled}
          onClick={props.onSave}
        >
          <Show when={props.pending} fallback={<CheckIcon class="size-4" />}>
            <Spinner size="sm" decorative />
          </Show>
        </Button>
      </Tooltip>
      <Tooltip label={t('settingsTeam.cancel')}>
        <Button
          variant="ghost"
          size="icon-sm"
          disabled={props.pending}
          onClick={props.onCancel}
        >
          <XIcon class="size-4" />
        </Button>
      </Tooltip>
    </div>
  );
}

const linkShareLabel = (scope: LinkShareScope): string =>
  match(scope)
    .with('NONE', () => t('settingsTeam.shareNone'))
    .with('PUBLIC', () => t('settingsTeam.sharePublic'))
    .with('TEAM', () => t('settingsTeam.shareTeam'))
    .exhaustive();

/** What the chosen default means for whoever gets a link. */
const linkShareConsequence = (scope: LinkShareScope): string =>
  match(scope)
    .with('NONE', () => t('settingsTeam.shareNoneText'))
    .with('PUBLIC', () => t('settingsTeam.sharePublicText'))
    .with('TEAM', () => t('settingsTeam.shareTeamText'))
    .exhaustive();

/** Team › General: name, slug, link sharing, and deletion. */
export function TeamGeneral(props: { team: TeamSummary }) {
  const { teamQuery, isOwner, isAdminOrOwner } = useTeamViewer(
    () => props.team
  );

  const patchTeamMutation = usePatchTeamMutation();
  const deleteTeamMutation = useDeleteTeamMutation();

  const [showDeleteTeamModal, setShowDeleteTeamModal] = createSignal(false);
  const [deleteConfirmation, setDeleteConfirmation] = createSignal('');
  const [editingTeamName, setEditingTeamName] = createSignal<
    string | undefined
  >(undefined);
  const [editingTeamSlug, setEditingTeamSlug] = createSignal<
    string | undefined
  >(undefined);
  const [teamSlugError, setTeamSlugError] = createSignal<string | undefined>(
    undefined
  );

  const deleteConfirmationPhrase = () =>
    t('settingsTeam.deletePhrase', { team: props.team.name });
  const canDeleteTeam = () =>
    deleteConfirmation() === deleteConfirmationPhrase();

  const teamNameValue = () => editingTeamName() ?? props.team.name;
  const hasTeamNameChanged = () => {
    const editing = editingTeamName();
    return editing !== undefined && editing.trim() !== props.team.name;
  };
  const teamNameError = () => {
    const editing = editingTeamName();
    return editing === undefined ? undefined : teamNameIssue(editing);
  };
  const teamNameCountColor = () => {
    const len = teamNameValue().trim().length;
    if (len > TEAM_NAME_MAX_LENGTH) return 'text-failure-ink';
    if (len > TEAM_NAME_MAX_LENGTH - 10) return 'text-alert-ink';
    return 'text-ink-muted';
  };

  const teamSlugValue = () => editingTeamSlug() ?? props.team.slug;
  const hasTeamSlugInputChanged = () => {
    const editing = editingTeamSlug();
    return editing !== undefined && editing !== props.team.slug;
  };
  const hasTeamSlugChanged = () => {
    const editing = editingTeamSlug();
    return (
      editing !== undefined &&
      normalizeTeamSlugInput(editing) !== props.team.slug
    );
  };
  const normalizedTeamSlugPreview = () => {
    const editing = editingTeamSlug();
    if (editing === undefined || !hasTeamSlugChanged()) return undefined;
    if (getTeamSlugError(editing)) return undefined;

    const normalized = normalizeTeamSlugInput(editing);
    return normalized === editing ? undefined : normalized;
  };
  const canSaveTeamSlug = () => {
    const editing = editingTeamSlug();
    return (
      editing !== undefined &&
      hasTeamSlugChanged() &&
      !patchTeamMutation.isPending &&
      getTeamSlugError(editing) === undefined
    );
  };

  // The team-wide default link-share scope for newly shared items. NONE
  // (stored as null) means link sharing starts off.
  const defaultLinkShare = () =>
    getLinkShareScope(teamQuery.data?.team.default_link_share);

  const handleChangeDefaultLinkShare = (scope: LinkShareScope) => {
    if (!props.team.id || patchTeamMutation.isPending) return;
    if (scope === defaultLinkShare()) return;
    patchTeamMutation.mutate(
      {
        teamId: props.team.id,
        request: { default_link_share: scope === NO_LINK_SHARE ? null : scope },
      },
      { onSuccess: () => toast.success(t('settingsTeam.linkSharingSaved')) }
    );
  };

  const handleSelectDefaultLinkShare = (id: string) => {
    const option = LINK_SHARE_SCOPE_OPTIONS.find((scope) => scope.value === id);
    if (option) handleChangeDefaultLinkShare(option.value);
  };

  const linkShareDisabled = () =>
    patchTeamMutation.isPending || teamQuery.isLoading;

  const handleSaveTeamName = () => {
    const newName = editingTeamName()?.trim();
    if (!props.team.id || !newName) return;

    // Validate against the same schema as the create flow (e.g. max length)
    // so rename can't push a name the create path would reject.
    const parsed = teamNameSchema.safeParse(newName);
    if (!parsed.success) return;

    patchTeamMutation.mutate(
      { teamId: props.team.id, request: { name: parsed.data } },
      {
        onSuccess: () => {
          setEditingTeamName(undefined);
          toast.success(t('settingsTeam.nameSaved'));
        },
      }
    );
  };

  const handleCancelTeamNameEdit = () => {
    setEditingTeamName(undefined);
  };

  const validateTeamSlug = (slug: string) => {
    const error = getTeamSlugError(slug);
    setTeamSlugError(error);
    return error === undefined;
  };

  const handleTeamSlugChange = (slug: string) => {
    setEditingTeamSlug(slug);
    validateTeamSlug(slug);
  };

  const handleSaveTeamSlug = () => {
    const editedSlug = editingTeamSlug();
    if (!props.team.id || editedSlug === undefined) return;
    if (!validateTeamSlug(editedSlug) || !hasTeamSlugChanged()) return;

    // Persist the normalized slug so the saved value matches the "Will save as"
    // preview (and the backend's UPPERCASE_UNDERSCORE format).
    patchTeamMutation.mutate(
      {
        teamId: props.team.id,
        request: { slug: normalizeTeamSlugInput(editedSlug) },
      },
      {
        onSuccess: () => {
          setEditingTeamSlug(undefined);
          setTeamSlugError(undefined);
          toast.success(t('settingsTeam.slugSaved'));
        },
      }
    );
  };

  const handleCancelTeamSlugEdit = () => {
    setEditingTeamSlug(undefined);
    setTeamSlugError(undefined);
  };

  const handleCopyGithubAutolinkUrl = async () => {
    const targetUrl = buildTeamTaskAutolinkTargetUrl(
      props.team.slug,
      getWebOrigin()
    );
    try {
      await navigator.clipboard.writeText(targetUrl);
      return true;
    } catch (error) {
      console.error('Failed to copy GitHub autolink URL', error);
      toast.failure(t('settingsTeam.copyAutolinkFailed'));
      return false;
    }
  };

  const handleDeleteTeam = () => {
    if (!props.team.id) return;

    deleteTeamMutation.mutate(
      { teamId: props.team.id },
      {
        onSuccess: () => {
          setDeleteConfirmation('');
          setShowDeleteTeamModal(false);
        },
      }
    );
  };

  const handleDeleteTeamModalClose = (open: boolean) => {
    if (!open) {
      setDeleteConfirmation('');
      setShowDeleteTeamModal(false);
    }
  };

  return (
    <>
      <SettingsPage title={t('settingsTeam.team')}>
        <SettingsSection title={t('settingsTeam.general')} target="General">
          <SettingsCard>
            <SettingsRow
              label={t('settingsTeam.name')}
              description={t('settingsTeam.nameDescription')}
              hideDescriptionOnMobile
            >
              <Show
                when={isOwner()}
                fallback={
                  <ReadOnlyField
                    value={props.team.name}
                    tooltip={t('settingsTeam.nameOwnerOnly')}
                  />
                }
              >
                <div class="flex items-center gap-2">
                  <div class="flex flex-col items-end gap-1 min-w-0">
                    <input
                      type="text"
                      value={teamNameValue()}
                      onInput={(e) => setEditingTeamName(e.currentTarget.value)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter') {
                          if (hasTeamNameChanged() && !teamNameError()) {
                            handleSaveTeamName();
                          }
                        } else if (e.key === 'Escape') {
                          handleCancelTeamNameEdit();
                          e.currentTarget.blur();
                        }
                      }}
                      placeholder={t('settingsTeam.namePlaceholder')}
                      class="settings-input w-56 mobile:w-32"
                      aria-invalid={!!teamNameError()}
                    />
                    <Show when={editingTeamName() !== undefined}>
                      <div class="flex w-full items-center justify-between gap-2 text-xs">
                        <Show when={teamNameError()} fallback={<span />}>
                          <span class="text-failure-ink">
                            {teamNameError()}
                          </span>
                        </Show>
                        <span class={cn('tabular-nums', teamNameCountColor())}>
                          {teamNameValue().length}/{TEAM_NAME_MAX_LENGTH}
                        </span>
                      </div>
                    </Show>
                  </div>
                  <Show when={hasTeamNameChanged()}>
                    <SaveCancelButtons
                      onSave={handleSaveTeamName}
                      onCancel={handleCancelTeamNameEdit}
                      saveDisabled={
                        patchTeamMutation.isPending || !!teamNameError()
                      }
                      pending={patchTeamMutation.isPending}
                    />
                  </Show>
                </div>
              </Show>
            </SettingsRow>

            <SettingsRow
              label={t('settingsTeam.slug')}
              description={t('settingsTeam.slugDescription')}
              hideDescriptionOnMobile
            >
              <Show
                when={isOwner()}
                fallback={
                  <ReadOnlyField
                    value={props.team.slug}
                    tooltip={t('settingsTeam.slugOwnerOnly')}
                  />
                }
              >
                <div class="flex items-center gap-2">
                  <div class="flex flex-col items-end gap-1 min-w-0">
                    <input
                      type="text"
                      value={teamSlugValue()}
                      onInput={(e) =>
                        handleTeamSlugChange(e.currentTarget.value)
                      }
                      onKeyDown={(e) => {
                        if (e.key === 'Enter') {
                          if (canSaveTeamSlug()) handleSaveTeamSlug();
                        } else if (e.key === 'Escape') {
                          handleCancelTeamSlugEdit();
                          e.currentTarget.blur();
                        }
                      }}
                      placeholder={t('settingsTeam.slugPlaceholder')}
                      class="settings-input w-56 mobile:w-32"
                      aria-invalid={!!teamSlugError()}
                    />
                    <Show when={teamSlugError()}>
                      <p class="text-xs text-failure-ink text-right">
                        {teamSlugError()}
                      </p>
                    </Show>
                    <Show when={normalizedTeamSlugPreview()}>
                      <p class="text-xs text-ink-muted text-right">
                        {t('settingsTeam.willSaveAs', {
                          slug: normalizedTeamSlugPreview() ?? '',
                        })}
                      </p>
                    </Show>
                  </div>
                  <Show when={hasTeamSlugInputChanged()}>
                    <SaveCancelButtons
                      onSave={handleSaveTeamSlug}
                      onCancel={handleCancelTeamSlugEdit}
                      saveDisabled={!canSaveTeamSlug()}
                      pending={patchTeamMutation.isPending}
                    />
                  </Show>
                </div>
              </Show>
            </SettingsRow>

            <SettingsRow
              label={t('settingsTeam.autolink')}
              description={t('settingsTeam.autolinkDescription', {
                prefix: `${props.team.slug}-`,
              })}
              hideDescriptionOnMobile
            >
              <CopyButton
                variant="secondary"
                size="sm"
                onClick={handleCopyGithubAutolinkUrl}
                icon={<CopyIcon class="size-4" />}
              >
                {t('settingsTeam.copyTarget')}
              </CopyButton>
            </SettingsRow>

            <Show when={isAdminOrOwner()}>
              <SettingsRow
                stackOnNarrow
                label={t('settingsTeam.linkSharing')}
                target="Default link sharing"
                description={
                  <>
                    {t('settingsTeam.linkSharingDescription')}
                    <span aria-live="polite" class="mt-1 block text-ink">
                      {linkShareConsequence(defaultLinkShare())}
                    </span>
                  </>
                }
              >
                {/* The three options need about 550px side by side, which a
                    720px page leaves inside its padding and the row's; a
                    narrower page picks the same scope from a dropdown. */}
                <Tabs
                  touch="segmented"
                  aria-label={t('settingsTeam.linkSharingScope')}
                  size="sm"
                  class="@max-[720px]/settings-page:hidden"
                  value={defaultLinkShare()}
                  options={LINK_SHARE_SCOPE_OPTIONS.map(({ value }) => ({
                    value,
                    label: linkShareLabel(value),
                    disabled: linkShareDisabled(),
                  }))}
                  onChange={handleChangeDefaultLinkShare}
                />
                <SettingsSelect
                  label="Default link sharing scope"
                  class="w-60 @[720px]/settings-page:hidden"
                  options={LINK_SHARE_SCOPE_OPTIONS.map((option) => ({
                    id: option.value,
                    name: linkShareLabel(option.value),
                  }))}
                  value={defaultLinkShare()}
                  onChange={handleSelectDefaultLinkShare}
                  disabled={linkShareDisabled()}
                />
              </SettingsRow>
            </Show>
          </SettingsCard>
        </SettingsSection>
        <Show when={isAdminOrOwner()}>
          <TeamBotLimits teamId={props.team.id} />
          <TeamAccountManagers />
        </Show>
        <Show when={isOwner()}>
          <SettingsSection
            title={t('settingsTeam.danger')}
            target="Delete team"
          >
            <SettingsCard>
              <SettingsRow
                stackOnNarrow
                label={t('settingsTeam.deleteTeam')}
                description={t('settingsTeam.deleteDescription')}
              >
                <Button
                  variant="danger"
                  size="sm"
                  onClick={() => setShowDeleteTeamModal(true)}
                >
                  <TrashIcon class="size-4" />
                  {t('settingsTeam.deleteTeam')}
                </Button>
              </SettingsRow>
            </SettingsCard>
          </SettingsSection>
        </Show>
      </SettingsPage>

      <Dialog
        open={showDeleteTeamModal()}
        onOpenChange={handleDeleteTeamModalClose}
      >
        <Panel depth={2} class="max-h-[75vh] text-ink rounded-xl">
          <Panel.Header class="px-2 gap-1">
            <Dialog.CloseButton as={Button} variant="ghost" size="icon-sm">
              <XIcon class="size-3.5 touch:size-6 shrink-0 pointer-events-none" />
            </Dialog.CloseButton>
            <Dialog.Title as="span" class="text-sm font-medium p-0 m-0">
              {t('settingsTeam.deleteTeam')}
            </Dialog.Title>
          </Panel.Header>
          <Panel.Body class="p-3 flex flex-col gap-3">
            <p>{t('settingsTeam.deleteText', { team: props.team.name })}</p>
            <p class="text-sm text-ink-muted">
              {t('settingsTeam.deleteConfirm', {
                phrase: deleteConfirmationPhrase(),
              })}
            </p>
            <input
              type="text"
              value={deleteConfirmation()}
              onInput={(e) => setDeleteConfirmation(e.currentTarget.value)}
              placeholder={deleteConfirmationPhrase()}
              class="settings-input w-full"
            />
            <div class="flex justify-end gap-1 pt-2">
              <Button
                variant="ghost"
                disabled={deleteTeamMutation.isPending}
                onClick={() => handleDeleteTeamModalClose(false)}
              >
                {t('settingsTeam.cancel')}
              </Button>
              <Button
                variant="secondary"
                disabled={!canDeleteTeam() || deleteTeamMutation.isPending}
                onClick={handleDeleteTeam}
              >
                <Show
                  when={deleteTeamMutation.isPending}
                  fallback={t('settingsTeam.deleteTeam')}
                >
                  <Spinner size="sm" decorative />
                </Show>
              </Button>
            </div>
          </Panel.Body>
        </Panel>
      </Dialog>
    </>
  );
}
