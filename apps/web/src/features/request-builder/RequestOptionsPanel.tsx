/**
 * The composer's Options panel: extra instructions and an answer format for
 * the message being written, chips that keep them visible once the panel is
 * closed, and a preview of exactly what Send will deliver.
 */

import { promptActionOf } from '@app/features/block-agent/component/prompt-action';
import { interfaceLanguage, t } from '@app/lib/i18n';
import { lazy } from '@core/util/lazy';
import SlidersIcon from '@icon/system/regular/sliders-horizontal.svg';
import X from '@icon/system/regular/x.svg';
import { Button, Checkbox, TextField } from '@ui';
import {
  createSignal,
  ErrorBoundary,
  For,
  onMount,
  Show,
  Suspense,
} from 'solid-js';
import type { RequestMatch } from './core/request-routing';
import { untouchedRequestTemplate } from './core/templates';
import type { FeedbackStore } from './feedback-store';
import { FeedbackSummary } from './RequestFeedback';
import {
  RequestTemplatePicker,
  requestTemplateTitle,
} from './RequestTemplatePicker';
import {
  type CompiledRequest,
  REQUEST_OUTPUT_FORMATS,
  type RequestOptions,
  type RequestOutputFormat,
} from './request-options';

const RequestLibraryPicker = lazy(() => import('./RequestLibraryPicker'));

const text = (en: string, ru: string) =>
  interfaceLanguage() === 'en' ? en : ru;

const formatLabel = (format: RequestOutputFormat) =>
  ({
    text: text('Text', 'Текст'),
    table: text('Table', 'Таблица'),
    json: 'JSON',
    report: text('Report', 'Отчёт'),
  })[format];

export const requestOptionsLabel = () => text('Options', 'Параметры');

/** The sliders button beside the model selector. */
export function RequestOptionsTrigger(props: {
  open: boolean;
  active: boolean;
  suggested: boolean;
  disabled?: boolean;
  onToggle: () => void;
}) {
  return (
    <Button
      type="button"
      variant={props.open || props.active ? 'secondary' : 'ghost'}
      size="icon-sm"
      class="relative shrink-0"
      aria-label={requestOptionsLabel()}
      aria-expanded={props.open}
      aria-description={
        props.suggested ? t('agentControls.libraryHint') : undefined
      }
      tooltip={
        props.suggested
          ? t('agentControls.libraryHint')
          : text(
              'Instructions and answer format for this message',
              'Инструкции и формат ответа для этого сообщения'
            )
      }
      disabled={props.disabled}
      onClick={() => props.onToggle()}
    >
      <Show when={props.suggested && !props.open}>
        <span
          data-testid="request-suggestion-dot"
          aria-hidden="true"
          class="absolute top-0.5 right-0.5 size-1.5 rounded-full bg-accent pointer-events-none"
        />
      </Show>
      <SlidersIcon class="size-4 shrink-0 pointer-events-none" />
    </Button>
  );
}

/** Active options as removable chips while the panel is closed. */
export function RequestOptionChips(props: {
  options: RequestOptions;
  onChange: (patch: Partial<RequestOptions>) => void;
  disabled?: boolean;
}) {
  // Instructions still in a template's words show as that template.
  const instructionsLabel = () => {
    const template = untouchedRequestTemplate(props.options);
    return template
      ? requestTemplateTitle(template)
      : text('Instructions', 'Инструкции');
  };
  const chips = () => [
    ...(props.options.format !== 'text'
      ? [
          {
            label: formatLabel(props.options.format),
            remove: { format: 'text' } as Partial<RequestOptions>,
          },
        ]
      : []),
    ...(props.options.instructions.trim()
      ? [
          {
            label: instructionsLabel(),
            remove: { instructions: '', template: null },
          },
        ]
      : []),
    ...(props.options.keep
      ? [
          {
            label: text('Next messages too', 'И для следующих'),
            remove: { keep: false },
          },
        ]
      : []),
  ];
  return (
    <Show when={chips().length > 0}>
      <ul
        class="flex min-w-0 flex-wrap items-center gap-1.5 px-1 pb-1.5"
        aria-label={text('Message options', 'Параметры сообщения')}
      >
        <For each={chips()}>
          {(chip) => (
            <li class="flex items-center gap-0.5 rounded-full bg-panel py-0.5 pr-0.5 pl-2.5 text-xs text-ink-muted">
              <span>{chip.label}</span>
              <Button
                type="button"
                variant="ghost"
                size="icon-xs"
                aria-label={text(
                  `Remove ${chip.label}`,
                  `Убрать: ${chip.label}`
                )}
                disabled={props.disabled}
                onClick={() => props.onChange(chip.remove)}
              >
                <X class="size-3 shrink-0 pointer-events-none" />
              </Button>
            </li>
          )}
        </For>
      </ul>
    </Show>
  );
}

/** The message Send will deliver, as text and as the action sent to the agent. */
export function RequestPreview(props: { request: CompiledRequest }) {
  const [view, setView] = createSignal<'text' | 'json'>('text');
  const json = () =>
    JSON.stringify(
      promptActionOf(
        props.request.prompt,
        props.request.attachments,
        props.request.turnOptions
      ),
      null,
      2
    );
  return (
    <section
      class="flex min-w-0 flex-col gap-1.5"
      aria-label={text('Preview', 'Предпросмотр')}
    >
      <div class="flex items-center gap-1" role="group">
        <span class="mr-auto text-xs font-medium text-ink-muted">
          {text('Preview', 'Предпросмотр')}
        </span>
        <Button
          type="button"
          size="sm"
          variant={view() === 'text' ? 'secondary' : 'ghost'}
          aria-pressed={view() === 'text'}
          onClick={() => setView('text')}
        >
          {text('Message', 'Сообщение')}
        </Button>
        <Button
          type="button"
          size="sm"
          variant={view() === 'json' ? 'secondary' : 'ghost'}
          aria-pressed={view() === 'json'}
          onClick={() => setView('json')}
        >
          JSON
        </Button>
      </div>
      <pre
        data-testid="request-preview"
        class="max-h-40 min-w-0 overflow-auto whitespace-pre-wrap break-words rounded-lg bg-panel p-2 text-xs text-ink"
      >
        {view() === 'json' ? json() : props.request.prompt}
      </pre>
    </section>
  );
}

/** The panel above the input. Text options are requests, not limits. */
export function RequestOptionsPanel(props: {
  options: RequestOptions;
  onChange: (patch: Partial<RequestOptions>) => void;
  request: CompiledRequest;
  draft: string;
  matches: RequestMatch[];
  feedback: FeedbackStore;
  scope?: string;
  /** Offer keeping the options for this chat's next messages. */
  canKeep: boolean;
  disabled?: boolean;
  onClose: () => void;
  onAddContext?: () => void;
  onOpenAgentSettings?: () => void;
}) {
  let instructions: HTMLTextAreaElement | undefined;
  let title: HTMLHeadingElement | undefined;
  // The first action is inspecting suggestions. Avoid opening the phone
  // keyboard over them or skipping the controls above the instructions.
  onMount(() => {
    const target =
      props.matches.length || props.options.selection ? title : instructions;
    target?.focus({ preventScroll: true });
  });
  return (
    <section
      data-composer-controls
      onKeyDown={(event) => {
        if (
          event.key !== 'Escape' ||
          event.defaultPrevented ||
          event.isComposing
        )
          return;
        event.preventDefault();
        event.stopPropagation();
        props.onClose();
      }}
      class="mb-2 flex max-h-[min(32rem,45dvh)] min-w-0 flex-col gap-3 overflow-y-auto overscroll-contain rounded-2xl border border-edge-muted bg-surface p-3"
      aria-label={requestOptionsLabel()}
    >
      <div class="flex items-center gap-2">
        <h2
          ref={title}
          tabIndex={-1}
          class="mr-auto text-sm font-medium text-ink"
        >
          {requestOptionsLabel()}
        </h2>
        <Show when={props.onOpenAgentSettings}>
          <Button
            type="button"
            variant="link"
            size="sm"
            onClick={() => props.onOpenAgentSettings?.()}
          >
            {text('Open agent settings', 'Настройки агента')}
          </Button>
        </Show>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-label={text('Close options', 'Закрыть параметры')}
          onClick={() => props.onClose()}
        >
          <X class="size-4 shrink-0 pointer-events-none" />
        </Button>
      </div>
      <Show
        when={
          props.matches.length > 0 || props.options.libraryStart !== undefined
        }
      >
        <ErrorBoundary
          fallback={
            <p class="text-xs text-ink-muted">
              {t('agentControls.libraryUnavailable')}
            </p>
          }
        >
          <Suspense
            fallback={
              <p class="text-xs text-ink-muted">
                {t('agentControls.libraryLoading')}
              </p>
            }
          >
            <RequestLibraryPicker
              feedback={props.feedback}
              draft={props.draft}
              matches={props.matches}
              scope={props.scope}
              options={props.options}
              onChange={props.onChange}
              disabled={props.disabled}
            />
          </Suspense>
        </ErrorBoundary>
      </Show>
      <Show when={props.feedback.owner()} keyed>
        <FeedbackSummary store={props.feedback} />
      </Show>
      <RequestTemplatePicker
        options={props.options}
        onChange={props.onChange}
        disabled={props.disabled}
      />
      <TextField
        value={props.options.instructions}
        onChange={(instructions) => props.onChange({ instructions })}
        disabled={props.disabled}
      >
        <TextField.TextArea
          ref={instructions}
          aria-label={text('Instructions', 'Инструкции')}
          placeholder={text(
            'Extra instructions for this message',
            'Дополнительные инструкции к сообщению'
          )}
          rows={2}
        />
      </TextField>
      <div
        class="flex flex-wrap items-center gap-1"
        role="group"
        aria-label={text('Answer format', 'Формат ответа')}
      >
        <span class="mr-1 text-xs text-ink-muted">
          {text('Answer format', 'Формат ответа')}
        </span>
        <For each={REQUEST_OUTPUT_FORMATS}>
          {(format) => (
            <Button
              type="button"
              size="sm"
              variant={props.options.format === format ? 'secondary' : 'ghost'}
              aria-pressed={props.options.format === format}
              disabled={props.disabled}
              onClick={() => props.onChange({ format })}
            >
              {formatLabel(format)}
            </Button>
          )}
        </For>
        <Show when={props.onAddContext}>
          <Button
            type="button"
            size="sm"
            variant="ghost"
            class="ml-auto"
            disabled={props.disabled}
            tooltip={text(
              'Mention a document, person, or channel with @',
              'Упомянуть документ, человека или канал через @'
            )}
            onClick={() => props.onAddContext?.()}
          >
            {text('Add context', 'Добавить контекст')}
          </Button>
        </Show>
      </div>
      <Show when={props.canKeep}>
        <Checkbox
          checked={props.options.keep}
          onChange={(keep: boolean) => props.onChange({ keep })}
          disabled={props.disabled}
        >
          <Checkbox.Control />
          <Checkbox.Label class="text-sm">
            {text(
              'Use for next messages in this chat',
              'Использовать для следующих сообщений в этом чате'
            )}
          </Checkbox.Label>
        </Checkbox>
      </Show>
      <p class="text-xs text-ink-muted">
        {text(
          'Options are added to the message as text. The agent is asked to follow them; its permissions, tools and budget stay the same.',
          'Параметры добавляются к сообщению текстом. Агента просят их учесть; его права, инструменты и бюджет не меняются.'
        )}
      </p>
      <RequestPreview request={props.request} />
    </section>
  );
}
