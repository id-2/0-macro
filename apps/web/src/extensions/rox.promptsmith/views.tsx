// SolidJS views for `rox.promptsmith` using @rox-one/extension-sdk/ui.

import type { SlotProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  DiffView,
  EmptyStatePanel,
  Input,
  Select,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
import { createMemo, createSignal, For, Show } from 'solid-js';
import { PROMPT_TONE_OPTIONS, type PromptTone, refinePrompt } from './model';

let lastAppliedRewrite: string | undefined;

export function getLastAppliedRewrite(): string | undefined {
  return lastAppliedRewrite;
}

export function resetPromptsmithRuntime(): void {
  lastAppliedRewrite = undefined;
}

export function PromptsmithAccessoryView(
  props: SlotProps<'composer-accessory'>
) {
  const t = useHostTranslate(props.host);
  const [expanded, setExpanded] = createSignal(false);
  const [draft, setDraft] = createSignal('');
  const [tone, setTone] = createSignal<PromptTone>('structured');
  const [diffStyle, setDiffStyle] = createSignal<'split' | 'unified'>(
    'unified'
  );
  const [appliedNote, setAppliedNote] = createSignal('');

  const toneOptions = createMemo(() =>
    PROMPT_TONE_OPTIONS.map((opt) => ({
      value: opt.value,
      label: t(opt.labelKey),
    }))
  );

  const refinement = createMemo(() => refinePrompt(draft(), tone()));

  const handleApply = () => {
    const result = refinement();
    if (!result.refined) return;
    lastAppliedRewrite = result.refined;
    setDraft(result.refined);
    setAppliedNote(t('status_applied'));
  };

  return (
    <div
      class="flex flex-col gap-2"
      data-testid="promptsmith-accessory"
      data-session-id={props.props.sessionId ?? ''}
    >
      <div class="flex flex-wrap items-center gap-2">
        <Button
          size="xs"
          variant={expanded() ? 'primary' : 'outline'}
          onClick={() => setExpanded(!expanded())}
        >
          {expanded() ? t('action_close') : t('action_open')}
        </Button>
        <Show when={refinement().hints.length > 0}>
          <Badge
            variant="outline"
            size="xs"
            data-testid="promptsmith-hint-count"
          >
            {t('badge_hints_count', { count: refinement().hints.length })}
          </Badge>
        </Show>
      </div>

      <Show when={expanded()}>
        <Card variant="outlined" data-testid="promptsmith-editor">
          <Card.Header class="pb-1">
            <Card.Title class="text-xs font-semibold text-ink">
              {t('slot_accessory_title')}
            </Card.Title>
          </Card.Header>
          <Card.Body class="flex flex-col gap-2 p-3">
            <div class="flex flex-wrap items-center gap-2">
              <div class="min-w-44 flex-1">
                <Input
                  size="sm"
                  aria-label={t('aria_draft_input')}
                  placeholder={t('placeholder_draft')}
                  value={draft()}
                  onInput={(
                    event: InputEvent & { currentTarget: HTMLInputElement }
                  ) => {
                    setDraft(event.currentTarget.value);
                    setAppliedNote('');
                  }}
                />
              </div>
              <Select
                options={toneOptions()}
                optionValue="value"
                optionTextValue="label"
                aria-label={t('aria_tone_select')}
                value={
                  toneOptions().find((opt) => opt.value === tone()) ??
                  toneOptions()[0]
                }
                onChange={(opt: { value: string; label: string } | null) => {
                  if (
                    opt &&
                    (opt.value === 'concise' ||
                      opt.value === 'technical' ||
                      opt.value === 'structured' ||
                      opt.value === 'strict')
                  ) {
                    setTone(opt.value);
                  }
                }}
              >
                <Select.Trigger class="h-7 w-36 text-xs">
                  <Select.Value>
                    {(state?: {
                      selectedOption?: () => { value: string; label: string };
                    }) => state?.selectedOption?.()?.label}
                  </Select.Value>
                  <Select.Icon />
                </Select.Trigger>
                <Select.Content>
                  <Select.Listbox />
                </Select.Content>
              </Select>
            </div>

            <Show
              when={refinement().original.length > 0}
              fallback={
                <EmptyStatePanel centered title={t('empty_title')}>
                  <p class="text-xs text-ink-muted">{t('empty_body')}</p>
                </EmptyStatePanel>
              }
            >
              <Show when={refinement().hints.length > 0}>
                <div
                  class="flex flex-col gap-1"
                  data-testid="promptsmith-hints"
                >
                  <For each={refinement().hints}>
                    {(hint) => (
                      <div class="flex items-center gap-2 text-xs text-ink-muted">
                        <Badge variant="outline" size="xs">
                          {hint.severity === 'warn'
                            ? t('severity_warn')
                            : t('severity_info')}
                        </Badge>
                        <span>
                          {t(hint.messageKey, { excerpt: hint.excerpt })}
                        </span>
                      </div>
                    )}
                  </For>
                </div>
              </Show>

              <div data-testid="promptsmith-diff">
                <DiffView.Root
                  patch={refinement().patch}
                  diffStyle={diffStyle()}
                  files={[
                    {
                      path: 'prompt.md',
                      kind: 'modified',
                      additions: refinement().additions,
                      deletions: refinement().deletions,
                      binary: false,
                      patchOmitted: false,
                    },
                  ]}
                >
                  <div class="mb-1 flex justify-end">
                    <DiffView.StyleToggle
                      value={diffStyle()}
                      onChange={setDiffStyle}
                    />
                  </div>
                  <DiffView.Stack />
                </DiffView.Root>
              </div>

              <div class="flex flex-wrap items-center gap-2">
                <Button size="xs" variant="primary" onClick={handleApply}>
                  {t('action_apply')}
                </Button>
                <Show when={appliedNote()}>
                  <span class="text-xs text-ink-muted" role="status">
                    {appliedNote()}
                  </span>
                </Show>
              </div>
            </Show>
          </Card.Body>
        </Card>
      </Show>
    </div>
  );
}
