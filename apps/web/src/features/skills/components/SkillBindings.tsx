import { t } from '@app/lib/i18n';
import RepeatIcon from '@icon/system/regular/repeat.svg';
import RobotIcon from '@icon/system/regular/robot.svg';
import type {
  RegisteredSkillDetail,
  SkillBindingRecord,
  SkillBindingTargetKind,
} from '@service-storage/skills';
import { Button, Input } from '@ui';
import { createSignal, For, Show } from 'solid-js';
import { Dynamic } from 'solid-js/web';
import { match } from 'ts-pattern';
import {
  type BindingTarget,
  bindingTargetName,
  isBindingIgnored,
  unboundTargets,
} from '../core/skills-catalog';
import { ChoiceSelect } from './ChoiceSelect';

/** A select cannot hold an empty value, so the newest version has a name. */
const LATEST_REVISION = 'latest';

/** What a pin works on. The server also stores teammate pins, but no teammate reads them. */
const TARGET_KINDS = ['agent', 'routine'] as const;
type OfferedKind = (typeof TARGET_KINDS)[number];

/** Resolves to whether the binding was saved; the caller reports a failure. */
export type AddSkillBinding = (params: {
  skillId: string;
  targetKind: SkillBindingTargetKind;
  targetId: string;
  pinnedRevisionId?: string;
}) => Promise<boolean>;

/** The agents and routines the person can pin a skill to. */
export type BindingTargets = {
  items: BindingTarget[];
  loading: boolean;
  error: boolean;
};

function kindLabel(kind: SkillBindingTargetKind): string {
  return match(kind)
    .with('agent', () => t('skills.targetAgent'))
    .with('routine', () => t('skills.targetRoutine'))
    .with('teammate', () => t('skills.targetTeammate'))
    .exhaustive();
}

function chooseLabel(kind: OfferedKind): string {
  return match(kind)
    .with('agent', () => t('skills.bindingChooseAgent'))
    .with('routine', () => t('skills.bindingChooseRoutine'))
    .exhaustive();
}

function noneLabel(kind: OfferedKind): string {
  return match(kind)
    .with('agent', () => t('skills.bindingNoneAgent'))
    .with('routine', () => t('skills.bindingNoneRoutine'))
    .exhaustive();
}

/** Where a skill is pinned, and the form that pins it somewhere else. */
export function SkillBindings(props: {
  detail: RegisteredSkillDetail;
  busy: boolean;
  /** Without them a target is entered by its ID. */
  targets?: BindingTargets;
  onAdd: AddSkillBinding;
  onRemove: (skillId: string, bindingId: string) => void;
}) {
  return (
    <div class="flex flex-col gap-3">
      <Show
        when={props.detail.bindings.length > 0}
        fallback={
          <p class="text-xs text-ink-muted">{t('skills.bindingsEmpty')}</p>
        }
      >
        <ul class="flex flex-col divide-y divide-divider">
          <For each={props.detail.bindings}>
            {(binding) => (
              <BindingRow
                binding={binding}
                name={bindingTargetName(binding, props.targets?.items ?? [])}
                named={
                  props.targets !== undefined &&
                  !props.targets.loading &&
                  !props.targets.error
                }
                ignored={isBindingIgnored(binding, props.targets?.items ?? [])}
                latestVersion={props.detail.latestRevisionNumber}
                busy={props.busy}
                onUpdate={() =>
                  props.onAdd({
                    skillId: props.detail.id,
                    targetKind: binding.targetKind,
                    targetId: binding.targetId,
                    pinnedRevisionId: props.detail.latestRevisionId,
                  })
                }
                onRemove={() => props.onRemove(props.detail.id, binding.id)}
              />
            )}
          </For>
        </ul>
      </Show>
      <AddBindingForm
        detail={props.detail}
        busy={props.busy}
        targets={props.targets}
        onAdd={props.onAdd}
      />
    </div>
  );
}

function BindingRow(props: {
  binding: SkillBindingRecord;
  name: string | undefined;
  /** The names are loaded, so a missing one means the item isn't in them. */
  named: boolean;
  /** Nothing reads this pin. */
  ignored: boolean;
  latestVersion: number;
  busy: boolean;
  onUpdate: () => Promise<boolean>;
  onRemove: () => void;
}) {
  const shownName = () => props.name ?? props.binding.targetId;
  return (
    <li class="flex flex-wrap items-center gap-x-3 gap-y-1 py-2 first:pt-0 last:pb-0">
      <Dynamic
        component={
          props.binding.targetKind === 'routine' ? RepeatIcon : RobotIcon
        }
        class="size-4 shrink-0 text-ink-muted"
      />
      <div class="min-w-0 flex-1 basis-48">
        <p class="text-xs font-medium text-ink wrap-anywhere">{shownName()}</p>
        <p class="text-[11px] leading-4 text-ink-muted">
          {[
            kindLabel(props.binding.targetKind),
            t('skills.revisionBadge', {
              version: props.binding.pinnedRevisionNumber,
            }),
            props.named && !props.name && t('skills.bindingUnknownTarget'),
            props.binding.pinnedRevisionNumber < props.latestVersion &&
              t('skills.bindingBehind', { latest: props.latestVersion }),
          ]
            .filter(Boolean)
            .join(' · ')}
        </p>
        <Show when={props.ignored}>
          <p class="text-[11px] leading-4 text-alert-ink">
            {t('skills.bindingIgnored')}
          </p>
        </Show>
      </div>
      <Show
        when={
          !props.ignored &&
          props.binding.pinnedRevisionNumber < props.latestVersion
        }
      >
        <Button
          size="sm"
          variant="secondary"
          class="touch:h-11"
          disabled={props.busy}
          onClick={() => props.onUpdate()}
        >
          {t('skills.bindingUpdate', { latest: props.latestVersion })}
        </Button>
      </Show>
      <Button
        size="sm"
        variant="ghost"
        class="touch:h-11"
        disabled={props.busy}
        aria-description={t('skills.bindingRemoveLabel', { name: shownName() })}
        onClick={() => props.onRemove()}
      >
        {t('skills.bindingRemoveButton')}
      </Button>
    </li>
  );
}

function AddBindingForm(props: {
  detail: RegisteredSkillDetail;
  busy: boolean;
  targets?: BindingTargets;
  onAdd: AddSkillBinding;
}) {
  const [kind, setKind] = createSignal<OfferedKind>('agent');
  const [targetId, setTargetId] = createSignal('');
  const [revisionId, setRevisionId] = createSignal(LATEST_REVISION);
  const [byId, setById] = createSignal(false);

  const enterId = () => byId() || !props.targets || props.targets.error;
  const choices = () =>
    unboundTargets(
      props.targets?.items ?? [],
      kind(),
      props.detail.bindings
    ).map(({ id, name }) => ({ value: id, label: name }));

  const submit = async (event: SubmitEvent) => {
    event.preventDefault();
    const id = targetId().trim();
    if (!id || props.busy) return;
    const saved = await props.onAdd({
      skillId: props.detail.id,
      targetKind: kind(),
      targetId: id,
      pinnedRevisionId:
        revisionId() === LATEST_REVISION ? undefined : revisionId(),
    });
    if (!saved) return;
    setTargetId('');
    setRevisionId(LATEST_REVISION);
  };

  return (
    <form class="flex flex-col gap-2 pt-1" onSubmit={submit}>
      <div>
        <h4 class="text-xs font-medium text-ink">
          {t('skills.bindingAddTitle')}
        </h4>
        <p class="text-[11px] leading-4 text-ink-muted">
          {t('skills.bindingAddHint')}
        </p>
      </div>
      <Show when={props.targets?.error}>
        <p role="alert" class="text-xs text-ink-muted">
          {t('skills.bindingTargetsError')}
        </p>
      </Show>
      <div class="@container">
        <div class="grid grid-cols-1 gap-2 @md:grid-cols-[minmax(0,11rem)_minmax(0,1fr)]">
          <ChoiceSelect
            aria-label={t('skills.bindingTargetKindLabel')}
            options={TARGET_KINDS.map((value) => ({
              value,
              label: kindLabel(value),
            }))}
            value={kind()}
            onChange={(value) => {
              const next = TARGET_KINDS.find((item) => item === value);
              if (!next) return;
              setKind(next);
              setTargetId('');
            }}
          />
          <Show
            when={!enterId()}
            fallback={
              <Input
                size="md"
                aria-label={t('skills.bindingTargetIdLabel')}
                value={targetId()}
                placeholder={t('skills.bindingTargetIdPlaceholder')}
                onInput={(event) => setTargetId(event.currentTarget.value)}
              />
            }
          >
            <Show
              when={choices().length > 0 || props.targets?.loading}
              fallback={
                <p class="self-center text-xs text-ink-muted">
                  {noneLabel(kind())}
                </p>
              }
            >
              <ChoiceSelect
                aria-label={chooseLabel(kind())}
                placeholder={chooseLabel(kind())}
                options={choices()}
                value={targetId() || undefined}
                disabled={props.targets?.loading}
                onChange={setTargetId}
              />
            </Show>
          </Show>
          <ChoiceSelect
            aria-label={t('skills.bindingRevisionLabel')}
            options={[
              {
                value: LATEST_REVISION,
                label: t('skills.bindingRevisionLatest', {
                  version: props.detail.latestRevisionNumber,
                }),
              },
              ...props.detail.revisions
                .filter(({ id }) => id !== props.detail.latestRevisionId)
                .map((revision) => ({
                  value: revision.id,
                  label: t('skills.revisionBadge', {
                    version: revision.revisionNumber,
                  }),
                })),
            ]}
            value={revisionId()}
            onChange={setRevisionId}
          />
          <div class="flex flex-wrap items-center gap-2">
            <Button
              type="submit"
              size="md"
              variant="secondary"
              class="touch:h-11"
              disabled={props.busy || !targetId().trim()}
            >
              {t('skills.bindingAddButton')}
            </Button>
            <Show when={props.targets && !props.targets.error}>
              <Button
                size="md"
                variant="ghost"
                class="text-xs touch:h-11"
                onClick={() => {
                  setById((current) => !current);
                  setTargetId('');
                }}
              >
                {byId()
                  ? t('skills.bindingPickFromList')
                  : t('skills.bindingEnterId')}
              </Button>
            </Show>
          </div>
        </div>
      </div>
    </form>
  );
}
