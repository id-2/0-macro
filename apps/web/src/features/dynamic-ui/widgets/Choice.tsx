import { t } from '@app/lib/i18n';
import { createSignal, For, type JSX, Match, Show, Switch } from 'solid-js';
import { useChoiceAnswer } from '../choice-answer';
import type { WidgetOf } from '../view';

export type ChoiceProps = Omit<WidgetOf<'choice'>, 'type'>;

/**
 * One question with options. Inside a card that can take an answer (the
 * extension host provides {@link useChoiceAnswer}) the user picks and sends
 * once; anywhere else the options show read-only. Every text is a Solid text
 * node: a prompt or label never becomes markup.
 */
export function Choice(props: ChoiceProps): JSX.Element {
  const path = useChoiceAnswer();
  const [picked, setPicked] = createSignal<string[]>([]);
  const multiple = () => props.multiple === true;
  const locked = () =>
    !path || path.state() === 'sending' || path.state() === 'sent';
  const toggle = (value: string) => {
    if (locked()) return;
    setPicked((current) => {
      if (!multiple()) return [value];
      return current.includes(value)
        ? current.filter((one) => one !== value)
        : [...current, value];
    });
  };
  const send = () => {
    if (!path || picked().length === 0) return;
    path.send({ choiceId: props.choiceId, values: picked() });
  };

  return (
    <fieldset
      class="border-edge-muted flex flex-col gap-2 rounded border p-3"
      data-testid="dynamic-ui-choice"
    >
      <legend class="text-ink px-1 text-sm font-medium">{props.prompt}</legend>
      <For each={props.options}>
        {(option) => (
          <label class="flex cursor-pointer items-start gap-2 text-sm">
            <input
              type={multiple() ? 'checkbox' : 'radio'}
              name={props.choiceId}
              value={option.value}
              checked={picked().includes(option.value)}
              disabled={locked()}
              onChange={() => toggle(option.value)}
            />
            <span class="flex flex-col">
              <span class="text-ink">{option.label}</span>
              <Show when={option.description}>
                {(description) => (
                  <span class="text-ink-muted text-xs">{description()}</span>
                )}
              </Show>
            </span>
          </label>
        )}
      </For>
      <Show
        when={path}
        fallback={
          <p class="text-ink-extra-muted text-xs" role="note">
            {t('dynamicUiWidgets.choiceReadOnly')}
          </p>
        }
      >
        {(answer) => (
          <div class="flex items-center gap-2">
            <button
              type="button"
              class="bg-accent text-ink-inverse rounded px-3 py-1 text-sm disabled:opacity-50"
              disabled={locked() || picked().length === 0}
              onClick={send}
            >
              {t('dynamicUiWidgets.choiceSend')}
            </button>
            <Switch>
              <Match when={answer().state() === 'sending'}>
                <span class="text-ink-muted text-xs" role="status">
                  {t('dynamicUiWidgets.choiceSending')}
                </span>
              </Match>
              <Match when={answer().state() === 'sent'}>
                <span class="text-ink-muted text-xs" role="status">
                  {t('dynamicUiWidgets.choiceSent')}
                </span>
              </Match>
              <Match when={answer().errorCode() === 'too_late'}>
                <span class="text-ink-muted text-xs" role="alert">
                  {t('dynamicUiWidgets.choiceTooLate')}
                </span>
              </Match>
              <Match when={answer().state() === 'failed'}>
                <span class="text-ink-muted text-xs" role="alert">
                  {t('dynamicUiWidgets.choiceFailed')}
                </span>
              </Match>
            </Switch>
          </div>
        )}
      </Show>
    </fieldset>
  );
}
