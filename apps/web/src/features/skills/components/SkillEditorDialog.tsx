import { t } from '@app/lib/i18n';
import { Button, Dialog, Input } from '@ui';
import { createEffect, createSignal, Show } from 'solid-js';
import type { SkillDraftFormValues } from '../core/skills-catalog';

export type SkillEditorDialogMode =
  | { kind: 'closed' }
  | { kind: 'create'; initial: SkillDraftFormValues }
  | { kind: 'fork'; initial: SkillDraftFormValues }
  | { kind: 'edit'; skillId: string; initial: SkillDraftFormValues };

export function SkillEditorDialog(props: {
  mode: SkillEditorDialogMode;
  submitting: boolean;
  onClose: () => void;
  onSubmit: (values: SkillDraftFormValues) => Promise<void>;
}) {
  const [scopeKind, setScopeKind] = createSignal<'personal' | 'team'>(
    'personal'
  );
  const [ownerTeamId, setOwnerTeamId] = createSignal('');
  const [forkFromSkillId, setForkFromSkillId] = createSignal<
    string | undefined
  >(undefined);
  const [title, setTitle] = createSignal('');
  const [slug, setSlug] = createSignal('');
  const [description, setDescription] = createSignal('');
  const [tagsInput, setTagsInput] = createSignal('');
  const [markdownBody, setMarkdownBody] = createSignal('');

  createEffect(() => {
    const current = props.mode;
    if (current.kind === 'closed') return;
    setScopeKind(current.initial.scopeKind);
    setOwnerTeamId(current.initial.ownerTeamId);
    setForkFromSkillId(current.initial.forkFromSkillId);
    setTitle(current.initial.title);
    setSlug(current.initial.slug);
    setDescription(current.initial.description);
    setTagsInput(current.initial.tagsInput);
    setMarkdownBody(current.initial.markdownBody);
  });

  const dialogTitle = () => {
    switch (props.mode.kind) {
      case 'fork':
        return t('skills.dialogForkTitle');
      case 'edit':
        return t('skills.dialogEditTitle');
      default:
        return t('skills.dialogCreateTitle');
    }
  };

  const submitLabel = () => {
    switch (props.mode.kind) {
      case 'fork':
        return t('skills.actionCreateFork');
      case 'edit':
        return t('skills.actionPublish');
      default:
        return t('skills.actionCreate');
    }
  };

  const handleSubmit = async (e: SubmitEvent) => {
    e.preventDefault();
    if (!title().trim() || !markdownBody().trim() || props.submitting) return;
    await props.onSubmit({
      scopeKind: scopeKind(),
      ownerTeamId: ownerTeamId(),
      forkFromSkillId: forkFromSkillId(),
      title: title(),
      slug: slug(),
      description: description(),
      tagsInput: tagsInput(),
      markdownBody: markdownBody(),
    });
  };

  return (
    <Dialog
      open={props.mode.kind !== 'closed'}
      onOpenChange={(open) => {
        if (!open) props.onClose();
      }}
    >
      <div class="w-full max-w-2xl rounded-xl border border-edge bg-surface p-5 shadow-lg">
        <form
          class="flex flex-col gap-3"
          onSubmit={(e) => void handleSubmit(e)}
        >
          <h2 class="text-base font-semibold text-ink">{dialogTitle()}</h2>

          <Show when={props.mode.kind !== 'edit'}>
            <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <label class="flex flex-col gap-1 text-xs text-ink-muted">
                <span>{t('skills.fieldScopeLabel')}</span>
                <select
                  class="h-8 rounded-lg border border-edge bg-surface px-2 text-xs text-ink"
                  value={scopeKind()}
                  onChange={(e) =>
                    setScopeKind(e.currentTarget.value as 'personal' | 'team')
                  }
                >
                  <option value="personal">{t('skills.scopePersonal')}</option>
                  <option value="team">{t('skills.scopeTeam')}</option>
                </select>
              </label>

              <Show when={scopeKind() === 'team'}>
                <label class="flex flex-col gap-1 text-xs text-ink-muted">
                  <span>{t('skills.fieldTeamIdLabel')}</span>
                  <Input
                    size="sm"
                    value={ownerTeamId()}
                    placeholder={t('skills.fieldTeamIdPlaceholder')}
                    onInput={(e) => setOwnerTeamId(e.currentTarget.value)}
                  />
                </label>
              </Show>
            </div>
          </Show>

          <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <label class="flex flex-col gap-1 text-xs text-ink-muted">
              <span>{t('skills.fieldTitleLabel')}</span>
              <Input
                size="sm"
                value={title()}
                placeholder={t('skills.fieldTitlePlaceholder')}
                onInput={(e) => setTitle(e.currentTarget.value)}
                required
              />
            </label>

            <label class="flex flex-col gap-1 text-xs text-ink-muted">
              <span>{t('skills.fieldSlugLabel')}</span>
              <Input
                size="sm"
                value={slug()}
                placeholder={t('skills.fieldSlugPlaceholder')}
                onInput={(e) => setSlug(e.currentTarget.value)}
              />
            </label>
          </div>

          <label class="flex flex-col gap-1 text-xs text-ink-muted">
            <span>{t('skills.fieldDescriptionLabel')}</span>
            <Input
              size="sm"
              value={description()}
              placeholder={t('skills.fieldDescriptionPlaceholder')}
              onInput={(e) => setDescription(e.currentTarget.value)}
            />
          </label>

          <label class="flex flex-col gap-1 text-xs text-ink-muted">
            <span>{t('skills.fieldTagsLabel')}</span>
            <Input
              size="sm"
              value={tagsInput()}
              placeholder={t('skills.fieldTagsPlaceholder')}
              onInput={(e) => setTagsInput(e.currentTarget.value)}
            />
          </label>

          <label class="flex flex-col gap-1 text-xs text-ink-muted">
            <span>{t('skills.fieldMarkdownLabel')}</span>
            <textarea
              rows={10}
              class="w-full rounded-lg border border-edge bg-surface p-3 font-mono text-xs leading-relaxed text-ink outline-none focus:border-ink"
              value={markdownBody()}
              placeholder={t('skills.fieldMarkdownPlaceholder')}
              onInput={(e) => setMarkdownBody(e.currentTarget.value)}
              required
            />
          </label>

          <div class="mt-2 flex items-center justify-end gap-2">
            <Button
              type="button"
              size="sm"
              variant="ghost"
              onClick={() => props.onClose()}
            >
              {t('skills.actionCancel')}
            </Button>
            <Button
              type="submit"
              size="sm"
              variant="primary"
              disabled={
                props.submitting ||
                !title().trim() ||
                !markdownBody().trim() ||
                (scopeKind() === 'team' && !ownerTeamId().trim())
              }
            >
              {submitLabel()}
            </Button>
          </div>
        </form>
      </div>
    </Dialog>
  );
}
