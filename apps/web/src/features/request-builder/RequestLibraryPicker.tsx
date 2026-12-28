import { t } from '@app/lib/i18n';
import { Button, Checkbox, TextField } from '@ui';
import { createMemo, createSignal, For, Show, untrack } from 'solid-js';
import { createStore } from 'solid-js/store';
import { preferences } from './core/feedback';
import {
  appendRequestCards,
  beforeLibrary,
  LIBRARY_VERSION,
  type LibraryCard,
  type LibraryRole,
  libraryCard,
  type RequestPack,
  ROLES,
  requestPack,
} from './core/request-library';
import type { RequestMatch } from './core/request-routing';
import type { FeedbackStore } from './feedback-store';
import type { RequestOptions } from './request-options';

interface LibraryProps {
  feedback: FeedbackStore;
  options: RequestOptions;
  disabled?: boolean;
  onChange: (patch: Partial<RequestOptions>) => void;
}

function roleLabel(role: LibraryRole) {
  return {
    prompt: t('agentControls.libraryPrompt'),
    rule: t('agentControls.libraryRule'),
    workflow: t('agentControls.libraryWorkflow'),
    checklist: t('agentControls.libraryChecklist'),
    metric: t('agentControls.libraryMetric'),
  }[role];
}

export default function RequestLibraryPicker(
  props: LibraryProps & {
    matches: RequestMatch[];
    draft: string;
    scope?: string;
  }
) {
  // Temporary choices and field values belong to this draft and chat only.
  const context = createMemo(() => ({
    matches: props.matches,
    draft: props.draft,
    scope: props.scope,
  }));
  return (
    <Show when={context()} keyed>
      {({ matches, draft }) => {
        const saved = untrack(() => props.options.selection);
        const [choice, setChoice] = createSignal(
          matches.find((m) => m.id === saved?.workflow) ?? matches[0]
        );
        const pack = createMemo(
          () => choice() && requestPack(choice().id, draft)
        );
        const prefix = () =>
          beforeLibrary(props.options.instructions, props.options.libraryStart);
        return (
          <section
            class="flex min-w-0 shrink-0 flex-col gap-2 rounded-xl bg-panel p-2.5"
            aria-label={t('agentControls.libraryTitle')}
          >
            <Show when={prefix() !== undefined}>
              <div class="flex flex-wrap items-center gap-1 text-xs text-ink">
                <span class="mr-auto" role="status">
                  {props.options.selection?.workflow === choice()?.id &&
                  props.options.selection?.intent === pack()?.prompt[0].id
                    ? t('agentControls.libraryApplied')
                    : t('agentControls.libraryPrevious')}
                </span>
                <Button
                  type="button"
                  size="sm"
                  class="min-h-9"
                  variant="ghost"
                  disabled={props.disabled}
                  onClick={() => {
                    const before = prefix();
                    if (before !== undefined)
                      props.onChange({ instructions: before });
                  }}
                >
                  {t('agentControls.libraryUndo')}
                </Button>
              </div>
            </Show>
            <Show when={pack()}>
              {(data) => (
                <div class="flex min-w-0 flex-col gap-0.5">
                  <span class="text-xs text-ink-muted">
                    {t('agentControls.libraryTitle')} · {choice().id}
                  </span>
                  <span class="text-sm font-medium text-ink" aria-live="polite">
                    {data().workflow[0].title}
                  </span>
                  <span class="break-words text-xs text-ink-muted">
                    {t('agentControls.libraryReason', {
                      phrase: choice().reason,
                    })}
                  </span>
                </div>
              )}
            </Show>
            <Show when={matches.length > 1}>
              <div
                class="flex min-w-0 flex-wrap items-center gap-1"
                role="group"
                aria-label={t('agentControls.libraryMore')}
              >
                <For each={matches}>
                  {(item) => (
                    <Button
                      type="button"
                      size="sm"
                      class="min-h-9 max-w-full"
                      tooltip={libraryCard(item.id)?.title}
                      variant={choice() === item ? 'secondary' : 'ghost'}
                      aria-pressed={choice() === item}
                      disabled={props.disabled}
                      onClick={() => setChoice(item)}
                    >
                      <span class="truncate">
                        {libraryCard(item.id)?.title}
                      </span>
                    </Button>
                  )}
                </For>
              </div>
            </Show>
            <Show when={pack()} keyed>
              {(data) => (
                <PackEditor
                  pack={data}
                  draft={draft}
                  feedback={props.feedback}
                  options={props.options}
                  disabled={props.disabled}
                  onChange={props.onChange}
                />
              )}
            </Show>
          </section>
        );
      }}
    </Show>
  );
}

function PackEditor(
  props: LibraryProps & { pack: RequestPack; draft: string }
) {
  const workflow = props.pack.workflow[0].id;
  const intent = props.pack.prompt[0].id;
  const prior = untrack(() => props.options.selection);
  const saved =
    prior?.workflow === workflow && prior.intent === intent ? prior : undefined;
  const preferred = createMemo(() => {
    const data = props.feedback.data();
    return preferences(props.pack, data.paused ? [] : data.rows, props.draft);
  });
  const [standard, setStandard] = createSignal(false);
  const [expanded, setExpanded] = createSignal(false);
  const index: Partial<Record<LibraryRole, number>> = {};
  const excluded: Partial<Record<LibraryRole, boolean>> = {};
  if (saved) {
    for (const role of ROLES) {
      const i = props.pack[role].findIndex((c) => saved.cards.includes(c.id));
      if (i < 0) excluded[role] = true;
      else index[role] = i;
    }
  }
  const [state, setState] = createStore({
    excluded,
    index,
    values: { ...saved?.values } as Record<string, string>,
  });
  const indexOf = (role: LibraryRole) =>
    state.index[role] ??
    (standard()
      ? 0
      : Math.max(
          0,
          props.pack[role].findIndex((card) => preferred().has(card.id))
        ));
  const current = (role: LibraryRole) => props.pack[role][indexOf(role)];
  const selected = createMemo(() => {
    const cards: Partial<Record<LibraryRole, LibraryCard>> = {};
    for (const role of ROLES) {
      if (!state.excluded[role]) cards[role] = current(role);
    }
    return cards;
  });
  const instructions = () => props.options.instructions;
  const applied = () =>
    beforeLibrary(instructions(), props.options.libraryStart);
  const original = () => applied() ?? instructions();
  const next = createMemo(() =>
    appendRequestCards(original(), selected(), state.values)
  );
  const added = () => next().slice(original().length).trim();
  const canAdd = () => !!added() && next() !== instructions();
  const applyLabel = () => {
    if (!Object.keys(selected()).length) return t('agentControls.libraryEmpty');
    if (!canAdd()) return t('agentControls.libraryDone');
    return applied() !== undefined
      ? t('agentControls.libraryUpdate')
      : t('agentControls.libraryAdd');
  };
  const apply = () => {
    if (props.disabled || !canAdd()) return;
    const values: Record<string, string> = {};
    for (const field of selected().prompt?.fields ?? []) {
      if (state.values[field.key]) values[field.key] = state.values[field.key];
    }
    props.onChange({
      instructions: next(),
      libraryStart: original().length,
      selection: {
        workflow,
        intent,
        cards: Object.values(selected()).map((card) => card.id),
        values,
      },
    });
  };

  const applyButton = () => (
    <Button
      type="button"
      size="sm"
      class="min-h-9"
      variant="secondary"
      disabled={props.disabled || !canAdd()}
      onClick={apply}
    >
      {applyLabel()}
    </Button>
  );

  return (
    <>
      <Show when={preferred().size > 0 && !saved}>
        <div class="flex flex-wrap items-center gap-1 text-xs text-ink-muted">
          <span role="status">
            {standard()
              ? t('agentControls.feedbackDefault')
              : t('agentControls.feedbackLearned')}
          </span>
          <Button
            type="button"
            variant="ghost"
            size="sm"
            class="min-h-9"
            disabled={props.disabled}
            onClick={() => {
              for (const role of ROLES) setState('index', role, undefined);
              setStandard((prev) => !prev);
              for (const key of Object.keys(state.values))
                setState('values', key, '');
            }}
          >
            {standard()
              ? t('agentControls.feedbackUse')
              : t('agentControls.feedbackOriginal')}
          </Button>
        </div>
      </Show>
      <Show when={!expanded()}>
        <p class="break-words text-xs text-ink-muted">
          {ROLES.filter((role) => !state.excluded[role] && role !== 'workflow')
            .map((role) => current(role).title)
            .join(' · ')}
        </p>
      </Show>
      <div class="flex flex-wrap items-center gap-1">
        <Show when={!expanded()}>{applyButton()}</Show>
        <Button
          type="button"
          size="sm"
          variant="ghost"
          class="min-h-9"
          aria-expanded={expanded()}
          onClick={() => setExpanded((v) => !v)}
        >
          {expanded()
            ? t('agentControls.libraryCollapse')
            : t('agentControls.libraryEdit')}
        </Button>
      </div>
      <Show when={expanded()}>
        <For each={ROLES}>
          {(role) => (
            <div class="flex min-w-0 items-center gap-1.5">
              <Checkbox
                class="min-w-0 flex-1"
                checked={!state.excluded[role]}
                onChange={(checked: boolean) =>
                  setState('excluded', role, !checked)
                }
                disabled={props.disabled}
              >
                <Checkbox.Control />
                <Checkbox.Label class="min-w-0 break-words text-xs">
                  <span class="text-ink-muted">
                    {roleLabel(role)} · {current(role).id}{' '}
                  </span>
                  <span aria-live="polite">{current(role).title}</span>
                </Checkbox.Label>
              </Checkbox>
              <Show when={props.pack[role].length > 1}>
                <Button
                  type="button"
                  size="sm"
                  variant="ghost"
                  class="min-h-9 min-w-9"
                  aria-label={t('agentControls.libraryNext', {
                    type: roleLabel(role),
                  })}
                  disabled={props.disabled}
                  onClick={() => {
                    if (role === 'prompt') {
                      for (const key of Object.keys(state.values))
                        setState('values', key, '');
                    }
                    setState(
                      'index',
                      role,
                      (indexOf(role) + 1) % props.pack[role].length
                    );
                  }}
                >
                  {indexOf(role) + 1}/{props.pack[role].length} ›
                </Button>
              </Show>
            </div>
          )}
        </For>
        <Show when={selected().metric}>
          <p class="text-xs text-ink-muted">
            {t('agentControls.feedbackMetric')}
          </p>
        </Show>
        <Show when={selected().prompt}>
          {(prompt) => (
            <>
              <p class="text-xs text-ink-muted">
                {t('agentControls.libraryFields')}
              </p>
              <For each={prompt().fields}>
                {(field) => (
                  <TextField
                    value={state.values[field.key] ?? ''}
                    onChange={(value) => setState('values', field.key, value)}
                    disabled={props.disabled}
                  >
                    <TextField.Input
                      aria-label={field.label}
                      placeholder={
                        field.label +
                        ' · ' +
                        t('agentControls.libraryFromDraft')
                      }
                    />
                  </TextField>
                )}
              </For>
            </>
          )}
        </Show>
        <Show when={added()}>
          <pre
            class="max-h-40 overflow-auto whitespace-pre-wrap break-words rounded-lg bg-surface p-2 text-xs text-ink"
            aria-label={t('agentControls.libraryDetails')}
          >
            {added()}
          </pre>
        </Show>
        <span class="text-xs text-ink-muted">
          v{LIBRARY_VERSION} ·{' '}
          {Array.from(
            new Set(Object.values(selected()).flatMap((card) => card.sources))
          ).join(' · ')}
        </span>
      </Show>
      <Show when={props.options.keep}>
        <span class="text-xs text-ink-muted">
          {t('agentControls.libraryKeep')}
        </span>
      </Show>
      <Show when={expanded()}>
        <div class="flex flex-wrap items-center gap-1">{applyButton()}</div>
      </Show>
    </>
  );
}
