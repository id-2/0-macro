/**
 * The built-in templates in the Options panel. Picking one fills the
 * instructions and answer format the person has not edited and asks before
 * replacing the ones they have. It never touches the typed message or its
 * attachments.
 */

import { interfaceLanguage } from '@app/lib/i18n';
import { Button } from '@ui';
import { createSignal, createUniqueId, For, onMount, Show } from 'solid-js';
import {
  applyRequestTemplate,
  REQUEST_TEMPLATES,
  type RequestContextHint,
  type RequestTemplate,
  requestTemplate,
} from './core/templates';
import type { RequestOptions, RequestOptionsLanguage } from './request-options';

const language = (): RequestOptionsLanguage =>
  interfaceLanguage() === 'en' ? 'en' : 'ru';

const text = (en: string, ru: string) => (language() === 'en' ? en : ru);

const hintLabel = (hint: RequestContextHint) =>
  ({
    document: text('documents', 'документы'),
    link: text('links', 'ссылки'),
    pdf: 'PDF',
    email: text('emails', 'письма'),
    code: text('code', 'код'),
    diff: 'diff',
  })[hint];

/** The template's title in the interface language. */
export const requestTemplateTitle = (template: RequestTemplate) =>
  template.title[language()];

export function RequestTemplatePicker(props: {
  options: RequestOptions;
  onChange: (patch: Partial<RequestOptions>) => void;
  disabled?: boolean;
}) {
  // Edited fields the picked template would replace, until answered.
  const [pending, setPending] = createSignal<{
    template: RequestTemplate;
    fields: (keyof RequestOptions)[];
  }>();
  // The question belongs to the template still selected; a send or another
  // pick that moves on drops it.
  const question = () => {
    const asked = pending();
    return asked && asked.template.id === props.options.template
      ? asked
      : undefined;
  };
  let group: HTMLDivElement | undefined;

  const pick = (template: RequestTemplate) => {
    const { apply, confirm } = applyRequestTemplate(
      props.options,
      template,
      language()
    );
    props.onChange(apply);
    const fields = Object.keys(confirm) as (keyof RequestOptions)[];
    setPending(fields.length > 0 ? { template, fields } : undefined);
  };

  const answer = (replace: boolean) => {
    const asked = question();
    setPending(undefined);
    if (asked && replace) {
      // The template's values now, in the current language, for the fields
      // asked about only.
      const { apply, confirm } = applyRequestTemplate(
        props.options,
        asked.template,
        language()
      );
      const next: Partial<RequestOptions> = { ...apply, ...confirm };
      props.onChange(
        Object.fromEntries(
          asked.fields
            .filter((field) => field in next)
            .map((field) => [field, next[field]])
        )
      );
    }
    group
      ?.querySelector<HTMLButtonElement>('[aria-pressed="true"]')
      ?.focus({ preventScroll: true });
  };

  return (
    <div class="flex min-w-0 flex-col gap-1.5">
      <div
        ref={group}
        class="flex flex-wrap items-center gap-1"
        role="group"
        aria-label={text('Templates', 'Шаблоны')}
      >
        <span class="mr-1 text-xs text-ink-muted">
          {text('Template', 'Шаблон')}
        </span>
        <For each={REQUEST_TEMPLATES}>
          {(template) => (
            <Button
              type="button"
              size="sm"
              variant={
                props.options.template === template.id ? 'secondary' : 'ghost'
              }
              aria-pressed={props.options.template === template.id}
              tooltip={template.description[language()]}
              disabled={props.disabled}
              onClick={() => pick(template)}
            >
              {requestTemplateTitle(template)}
            </Button>
          )}
        </For>
      </div>
      <Show when={requestTemplate(props.options.template)}>
        {(template) => (
          <p class="text-xs text-ink-muted">
            {text('Suggested context: ', 'Подойдёт контекст: ')}
            {template().defaults.contextHints.map(hintLabel).join(', ')}
          </p>
        )}
      </Show>
      <Show when={question()}>
        {(asked) => (
          <ReplaceQuestion
            fields={asked().fields}
            disabled={props.disabled}
            onAnswer={answer}
          />
        )}
      </Show>
    </div>
  );
}

/**
 * Asks before a template replaces fields the person edited. Focus moves to
 * "Keep mine" so the question is read out and Enter keeps their text.
 */
function ReplaceQuestion(props: {
  fields: (keyof RequestOptions)[];
  disabled?: boolean;
  onAnswer: (replace: boolean) => void;
}) {
  const id = createUniqueId();
  let keep: HTMLButtonElement | undefined;
  onMount(() => keep?.focus({ preventScroll: true }));
  return (
    <div
      role="group"
      aria-labelledby={id}
      class="flex flex-wrap items-center gap-1 rounded-lg bg-panel p-2 text-xs text-ink"
    >
      <span id={id} class="mr-auto">
        {props.fields.includes('instructions') &&
        props.fields.includes('format')
          ? text(
              'Replace your instructions and answer format with the template’s?',
              'Заменить ваши инструкции и формат ответа на шаблонные?'
            )
          : props.fields.includes('instructions')
            ? text(
                'Replace your instructions with the template’s?',
                'Заменить ваши инструкции на шаблонные?'
              )
            : text(
                'Replace your answer format with the template’s?',
                'Заменить ваш формат ответа на шаблонный?'
              )}
      </span>
      <Button
        type="button"
        size="sm"
        variant="secondary"
        disabled={props.disabled}
        onClick={() => props.onAnswer(true)}
      >
        {text('Replace', 'Заменить')}
      </Button>
      <Button
        ref={keep}
        type="button"
        size="sm"
        variant="ghost"
        onClick={() => props.onAnswer(false)}
      >
        {text('Keep mine', 'Оставить мои')}
      </Button>
    </div>
  );
}
