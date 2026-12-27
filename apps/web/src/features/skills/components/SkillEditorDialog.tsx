import { t } from '@app/lib/i18n';
import { ActionDialogShell, Button, Dialog, Tabs, TextField } from '@ui';
import { createEffect, createSignal, on, Show } from 'solid-js';
import { createStore } from 'solid-js/store';
import { match } from 'ts-pattern';
import {
  createEmptySkillDraft,
  type SkillDraftFormValues,
  suggestSkillSlug,
} from '../core/skills-catalog';
import { ChoiceSelect } from './ChoiceSelect';
import { SkillMarkdownPreview } from './SkillMarkdownPreview';

export type SkillEditorDialogMode =
  | { kind: 'closed' }
  | { kind: 'create'; initial: SkillDraftFormValues }
  | { kind: 'fork'; initial: SkillDraftFormValues }
  | { kind: 'edit'; skillId: string; initial: SkillDraftFormValues };

export function SkillEditorDialog(props: {
  mode: SkillEditorDialogMode;
  submitting: boolean;
  /** The person's teams; without them a team is entered by its ID. */
  teams?: { id: string; name: string }[];
  onClose: () => void;
  onSubmit: (values: SkillDraftFormValues) => Promise<void>;
}) {
  const [draft, setDraft] = createStore(createEmptySkillDraft());
  const [preview, setPreview] = createSignal(false);

  createEffect(
    on(
      () => props.mode,
      (mode) => {
        if (mode.kind === 'closed') return;
        setPreview(false);
        setDraft({ forkFromSkillId: undefined, ...mode.initial });
      }
    )
  );

  const dialogTitle = () =>
    match(props.mode.kind)
      .with('fork', () => t('skills.dialogForkTitle'))
      .with('edit', () => t('skills.dialogEditTitle'))
      .with('create', 'closed', () => t('skills.dialogCreateTitle'))
      .exhaustive();
  const submitLabel = () =>
    match(props.mode.kind)
      .with('fork', () => t('skills.actionCreateFork'))
      .with('edit', () => t('skills.actionPublish'))
      .with('create', 'closed', () => t('skills.actionCreate'))
      .exhaustive();

  const suggestedSlug = () => suggestSkillSlug(draft.title);
  const slug = () => draft.slug.trim() || suggestedSlug();
  const needsSlug = () => Boolean(draft.title.trim()) && !slug();
  const slugHint = () => {
    if (draft.slug.trim() || !suggestedSlug())
      return t('skills.fieldSlugHintEmpty');
    return t('skills.fieldSlugHint', { slug: suggestedSlug() });
  };
  const ready = () =>
    Boolean(draft.title.trim() && draft.markdownBody.trim() && slug()) &&
    (draft.scopeKind !== 'team' || Boolean(draft.ownerTeamId.trim()));

  const handleSubmit = async (event: SubmitEvent) => {
    event.preventDefault();
    if (!ready() || props.submitting) return;
    await props.onSubmit({ ...draft, slug: slug() });
  };

  return (
    <Dialog
      open={props.mode.kind !== 'closed'}
      onOpenChange={(open) => {
        if (!open) props.onClose();
      }}
      class="w-180"
    >
      <form onSubmit={handleSubmit}>
        <ActionDialogShell>
          <ActionDialogShell.Body class="flex flex-col gap-4 space-y-0">
            <ActionDialogShell.Header>
              <ActionDialogShell.Title>{dialogTitle()}</ActionDialogShell.Title>
              <Show when={props.mode.kind !== 'create'}>
                <ActionDialogShell.Description>
                  {props.mode.kind === 'edit'
                    ? t('skills.editNote')
                    : t('skills.forkOriginalNote')}
                </ActionDialogShell.Description>
              </Show>
            </ActionDialogShell.Header>

            <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 items-start">
              <TextField
                required
                value={draft.title}
                onChange={(value) => setDraft('title', value)}
              >
                <TextField.Label>{t('skills.fieldTitleLabel')}</TextField.Label>
                <TextField.Input
                  placeholder={t('skills.fieldTitlePlaceholder')}
                />
              </TextField>
              <TextField
                value={draft.slug}
                validationState={needsSlug() ? 'invalid' : 'valid'}
                onChange={(value) => setDraft('slug', value)}
              >
                <TextField.Label>{t('skills.fieldSlugLabel')}</TextField.Label>
                <TextField.Input
                  placeholder={
                    suggestedSlug() || t('skills.fieldSlugPlaceholder')
                  }
                />
                <TextField.Description>{slugHint()}</TextField.Description>
                <TextField.ErrorMessage>
                  {t('skills.fieldSlugRequired')}
                </TextField.ErrorMessage>
              </TextField>
            </div>

            <Show when={props.mode.kind !== 'edit'}>
              <OwnerFields
                scopeKind={draft.scopeKind}
                teamId={draft.ownerTeamId}
                teams={props.teams}
                onScopeChange={(value) => {
                  const teams = props.teams ?? [];
                  setDraft({
                    scopeKind: value,
                    ownerTeamId:
                      value === 'team' && teams.length === 1
                        ? (teams[0]?.id ?? '')
                        : draft.ownerTeamId,
                  });
                }}
                onTeamChange={(value) => setDraft('ownerTeamId', value)}
              />
            </Show>

            <TextField
              value={draft.description}
              onChange={(value) => setDraft('description', value)}
            >
              <TextField.Label>
                {t('skills.fieldDescriptionLabel')}
              </TextField.Label>
              <TextField.Input
                placeholder={t('skills.fieldDescriptionPlaceholder')}
              />
              <TextField.Description>
                {t('skills.fieldDescriptionHint')}
              </TextField.Description>
            </TextField>

            <TextField
              value={draft.tagsInput}
              onChange={(value) => setDraft('tagsInput', value)}
            >
              <TextField.Label>{t('skills.fieldTagsLabel')}</TextField.Label>
              <TextField.Input placeholder={t('skills.fieldTagsPlaceholder')} />
              <TextField.Description>
                {t('skills.fieldTagsHint')}
              </TextField.Description>
            </TextField>

            <TextField
              required
              value={draft.markdownBody}
              onChange={(value) => setDraft('markdownBody', value)}
            >
              <div class="flex flex-wrap items-center justify-between gap-2">
                <TextField.Label>
                  {t('skills.fieldMarkdownLabel')}
                </TextField.Label>
                <Tabs
                  aria-label={t('skills.readingLabel')}
                  size="sm"
                  value={preview() ? 'preview' : 'write'}
                  onChange={(value) => setPreview(value === 'preview')}
                  options={[
                    { value: 'write', label: t('skills.writeTab') },
                    { value: 'preview', label: t('skills.previewTab') },
                  ]}
                />
              </div>
              <Show
                when={preview()}
                fallback={
                  <TextField.TextArea
                    rows={12}
                    class="resize-y font-mono text-xs leading-relaxed"
                    placeholder={t('skills.fieldMarkdownPlaceholder')}
                  />
                }
              >
                <div class="min-h-40 rounded-xl border border-edge-muted p-3">
                  <Show
                    when={draft.markdownBody.trim()}
                    fallback={
                      <p class="text-xs text-ink-muted">
                        {t('skills.previewEmpty')}
                      </p>
                    }
                  >
                    <SkillMarkdownPreview markdownBody={draft.markdownBody} />
                  </Show>
                </div>
              </Show>
              <TextField.Description>
                {t('skills.fieldMarkdownHint')}
              </TextField.Description>
            </TextField>
          </ActionDialogShell.Body>

          <ActionDialogShell.Footer>
            <Button
              size="md"
              variant="ghost"
              class="touch:h-11"
              onClick={() => props.onClose()}
            >
              {t('skills.actionCancel')}
            </Button>
            <Button
              type="submit"
              size="md"
              variant="primary"
              class="touch:h-11"
              disabled={props.submitting || !ready()}
            >
              {submitLabel()}
            </Button>
          </ActionDialogShell.Footer>
        </ActionDialogShell>
      </form>
    </Dialog>
  );
}

function OwnerFields(props: {
  scopeKind: 'personal' | 'team';
  teamId: string;
  teams: { id: string; name: string }[] | undefined;
  onScopeChange: (scopeKind: 'personal' | 'team') => void;
  onTeamChange: (teamId: string) => void;
}) {
  const hasNoTeam = () => props.teams?.length === 0;
  return (
    <div class="grid grid-cols-1 items-start gap-4 sm:grid-cols-2 items-start">
      <div class="flex flex-col items-start gap-2">
        <span class="text-[13px] leading-[18px] font-medium text-ink">
          {t('skills.fieldScopeLabel')}
        </span>
        <Tabs
          aria-label={t('skills.fieldScopeLabel')}
          size="md"
          value={props.scopeKind}
          onChange={props.onScopeChange}
          options={[
            { value: 'personal', label: t('skills.scopePersonalOption') },
            {
              value: 'team',
              label: t('skills.scopeTeamOption'),
              disabled: hasNoTeam(),
            },
          ]}
        />
        <Show when={hasNoTeam()}>
          <p class="text-xs text-ink-muted">{t('skills.fieldTeamNone')}</p>
        </Show>
      </div>
      <Show when={props.scopeKind === 'team'}>
        <Show
          when={props.teams}
          fallback={
            <TextField
              required
              value={props.teamId}
              onChange={props.onTeamChange}
            >
              <TextField.Label>{t('skills.fieldTeamIdLabel')}</TextField.Label>
              <TextField.Input
                placeholder={t('skills.fieldTeamIdPlaceholder')}
              />
            </TextField>
          }
        >
          {(teams) => (
            <div class="flex min-w-0 flex-col gap-2">
              <span class="text-[13px] leading-[18px] font-medium text-ink">
                {t('skills.fieldTeamLabel')}
              </span>
              <ChoiceSelect
                aria-label={t('skills.fieldTeamLabel')}
                placeholder={t('skills.fieldTeamPlaceholder')}
                options={teams().map(({ id, name }) => ({
                  value: id,
                  label: name,
                }))}
                value={props.teamId || undefined}
                onChange={props.onTeamChange}
              />
            </div>
          )}
        </Show>
      </Show>
    </div>
  );
}
