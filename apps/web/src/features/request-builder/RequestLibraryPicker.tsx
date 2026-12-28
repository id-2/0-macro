import { t } from '@app/lib/i18n';
import { Button, Checkbox, TextField } from '@ui';
import { createMemo, createSignal, For, Show } from 'solid-js';
import { createStore } from 'solid-js/store';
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
import type { RequestOptions } from './request-options';

interface LibraryProps {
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
        const [choice, setChoice] = createSignal(matches[0]);
        const pack = createMemo(() => requestPack(choice().id, draft));
        return (
          <Show when={pack()} keyed>
            {(data) => (
              <section
                class="flex min-w-0 shrink-0 flex-col gap-2 rounded-xl bg-panel p-2.5"
                aria-label={t('agentControls.libraryTitle')}
              >
                <div class="flex min-w-0 flex-col gap-0.5">
                  <span class="text-xs text-ink-muted">
                    {t('agentControls.libraryTitle')} · {choice().id}
                  </span>
                  <span class="text-sm font-medium text-ink">
                    {data.workflow[0].title}
                  </span>
                  <span class="break-words text-xs text-ink-muted">
                    {t('agentControls.libraryReason', {
                      phrase: choice().reason,
                    })}
                  </span>
                </div>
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
                          class="max-w-full"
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
                <PackEditor
                  pack={data}
                  options={props.options}
                  disabled={props.disabled}
                  onChange={props.onChange}
                />
              </section>
            )}
          </Show>
        );
      }}
    </Show>
  );
}

function PackEditor(props: LibraryProps & { pack: RequestPack }) {
  const [expanded, setExpanded] = createSignal(false);
  const [state, setState] = createStore<{
    excluded: Partial<Record<LibraryRole, boolean>>;
    index: Partial<Record<LibraryRole, number>>;
    values: Record<string, string>;
  }>({ excluded: {}, index: {}, values: {} });
  const current = (role: LibraryRole) =>
    props.pack[role][state.index[role] ?? 0];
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
    props.onChange({ instructions: next(), libraryStart: original().length });
  };

  return (
    <>
      <Show when={!expanded()}>
        <p class="break-words text-xs text-ink-muted">
          {ROLES.filter((role) => !state.excluded[role] && role !== 'workflow')
            .map((role) => current(role).title)
            .join(' · ')}
        </p>
      </Show>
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
                  {current(role).title}
                </Checkbox.Label>
              </Checkbox>
              <Show when={props.pack[role].length > 1}>
                <Button
                  type="button"
                  size="sm"
                  variant="ghost"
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
                      (old) => ((old ?? 0) + 1) % props.pack[role].length
                    );
                  }}
                >
                  {(state.index[role] ?? 0) + 1}/{props.pack[role].length} ›
                </Button>
              </Show>
            </div>
          )}
        </For>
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
      <div class="flex flex-wrap items-center gap-1">
        <Button
          type="button"
          size="sm"
          variant="secondary"
          disabled={props.disabled || !canAdd()}
          onClick={apply}
        >
          {applyLabel()}
        </Button>
        <Button
          type="button"
          size="sm"
          variant="ghost"
          aria-expanded={expanded()}
          onClick={() => setExpanded((v) => !v)}
        >
          {expanded()
            ? t('agentControls.libraryCollapse')
            : t('agentControls.libraryEdit')}
        </Button>
        <Show when={applied() !== undefined}>
          <Button
            type="button"
            size="sm"
            variant="ghost"
            disabled={props.disabled}
            onClick={() => {
              const before = applied();
              if (before !== undefined)
                props.onChange({ instructions: before });
            }}
          >
            {t('agentControls.libraryUndo')}
          </Button>
        </Show>
      </div>
    </>
  );
}
