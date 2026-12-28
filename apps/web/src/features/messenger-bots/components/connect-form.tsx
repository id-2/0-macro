import { ConnectionFactList } from '@app/features/settings/connections/integration-details';
import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import type { MessengerBotDescriptor } from '@service-storage/generated/schemas/messengerBotDescriptor';
import { Button, Item, TextField } from '@ui';
import { createSignal, createUniqueId, For, Show } from 'solid-js';
import { Dynamic } from 'solid-js/web';
import { chatProvider } from '../../external-chat/providers';
import {
  botFacts,
  fieldLabel,
  fieldPlaceholder,
  type Messenger,
  setupSteps,
  signedOutText,
} from '../core/messenger';

/**
 * No bot connected: how to get one, what the messenger's API asks for, and
 * what connecting means, all read before it is made.
 */
export function ConnectBot(props: {
  provider: Messenger;
  descriptor: MessengerBotDescriptor;
  signedOut: boolean;
  /** Resolves to why it failed, or nothing once connected. */
  onConnect: (fields: Record<string, string>) => Promise<string | undefined>;
}) {
  const service = () => chatProvider(props.provider);
  const label = () => service().label;
  const factsId = createUniqueId();
  const formId = createUniqueId();
  const [values, setValues] = createSignal<Record<string, string>>({});
  const [pending, setPending] = createSignal(false);
  const [failure, setFailure] = createSignal<string>();
  const complete = () =>
    props.descriptor.fields.every((field) => values()[field.name]?.trim());

  const submit = async (event: SubmitEvent) => {
    event.preventDefault();
    if (pending() || !complete()) return;
    setFailure(undefined);
    setPending(true);
    const reason = await props.onConnect(values());
    setPending(false);
    setFailure(reason);
    // A token stays on the page no longer than the attempt it was typed for.
    setValues((current) =>
      Object.fromEntries(
        props.descriptor.fields
          .filter((field) => !field.secret)
          .map((field) => [field.name, current[field.name] ?? ''])
      )
    );
  };

  return (
    <div class="flex flex-col gap-6">
      <Item variant="outlined">
        <Item.Media class={service().badgeClass}>
          <Dynamic component={service().icon} />
        </Item.Media>
        <Item.Content class="min-w-0">
          <Item.Title>
            {label()}
            <span
              class="ml-2 text-xs font-normal text-ink-muted"
              data-messenger-status
            >
              {props.signedOut
                ? t('externalChat.signedOut')
                : t('externalChat.notConnected')}
            </span>
          </Item.Title>
          <Item.Description>
            {props.signedOut
              ? signedOutText(props.provider, label())
              : t('messengerBots.connectBody', { provider: label() })}
          </Item.Description>
        </Item.Content>
      </Item>

      <section
        aria-labelledby={formId}
        class="flex max-w-2xl flex-col gap-4 px-1"
      >
        <h2 id={formId} class="text-sm font-semibold text-ink">
          {t('messengerBots.howTo')}
        </h2>
        <ol class="flex list-decimal flex-col gap-2 pl-5 text-sm leading-5 text-ink-muted">
          <For each={setupSteps(props.provider)}>
            {(step) => <li>{step}</li>}
          </For>
        </ol>
        <form
          class="ph-no-capture flex flex-col gap-4"
          aria-busy={pending()}
          onSubmit={(event) =>
            fireAndForget(submit(event), 'messenger-bots.connect')
          }
        >
          <For each={props.descriptor.fields}>
            {(field) => (
              <TextField
                value={values()[field.name] ?? ''}
                onChange={(value) => {
                  setValues((current) => ({ ...current, [field.name]: value }));
                  setFailure(undefined);
                }}
                validationState={failure() ? 'invalid' : 'valid'}
              >
                <TextField.Label>{fieldLabel(field.name)}</TextField.Label>
                {/* `new-password` keeps a browser from offering the person's
                    own saved passwords for a bot's token. */}
                <TextField.Input
                  type={field.secret ? 'password' : 'text'}
                  autocomplete={field.secret ? 'new-password' : 'off'}
                  autocapitalize="off"
                  spellcheck={false}
                  placeholder={fieldPlaceholder(field.name)}
                  readOnly={pending()}
                />
              </TextField>
            )}
          </For>
          <Show when={failure()}>
            <p role="alert" class="text-sm text-failure-ink">
              {failure()}
            </p>
          </Show>
          <div class="flex flex-wrap items-center gap-3">
            <Button
              type="submit"
              variant="primary"
              disabled={pending() || !complete()}
            >
              {pending()
                ? t('messengerBots.connecting', { provider: label() })
                : props.signedOut
                  ? t('externalChat.reconnect')
                  : t('externalChat.connect')}
            </Button>
            <span class="min-w-0 flex-1 text-xs leading-5 text-ink-muted">
              {t('messengerBots.sealed')}
            </span>
          </div>
        </form>
      </section>

      <section
        aria-labelledby={factsId}
        class="flex max-w-2xl flex-col gap-4 px-1"
      >
        <h2 id={factsId} class="text-sm font-semibold text-ink">
          {t('externalChat.beforeConnecting')}
        </h2>
        <ConnectionFactList
          facts={botFacts(props.descriptor, props.provider, label())}
        />
      </section>
    </div>
  );
}
