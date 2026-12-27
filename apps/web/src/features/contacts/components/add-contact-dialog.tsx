import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { ActionDialogShell, Button, Dialog, TextField } from '@ui';
import { createSignal, Show } from 'solid-js';
import { match } from 'ts-pattern';
import type { AddContactError } from '../queries/contacts-source';

/** Adds a person by address; stays open with the reason when it can't. */
export function AddContactDialog(props: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onAdd: (email: string, name: string) => Promise<AddContactError | undefined>;
}) {
  const [email, setEmail] = createSignal('');
  const [name, setName] = createSignal('');
  const [pending, setPending] = createSignal(false);
  const [failure, setFailure] = createSignal<AddContactError>();

  const changeOpen = (open: boolean) => {
    if (pending()) return;
    if (!open) {
      setEmail('');
      setName('');
      setFailure(undefined);
    }
    props.onOpenChange(open);
  };
  const submit = async () => {
    if (pending()) return;
    setFailure(undefined);
    setPending(true);
    const failed = await props.onAdd(email(), name());
    setPending(false);
    if (failed) setFailure(failed);
    else changeOpen(false);
  };
  const invalid = () => failure()?.kind === 'invalid-email';
  const failureMessage = () => {
    const current = failure();
    if (!current) return undefined;
    return match(current)
      .with({ kind: 'invalid-email' }, () => t('contacts.invalidEmail'))
      .with({ kind: 'save-failed' }, () => t('contacts.saveFailed'))
      .exhaustive();
  };

  return (
    <Dialog
      open={props.open}
      onOpenChange={changeOpen}
      position="center"
      class="ph-no-capture w-110"
      visibleScrim
    >
      <ActionDialogShell>
        <form
          class="flex min-h-0 flex-col"
          aria-busy={pending()}
          novalidate
          onSubmit={(event) => {
            event.preventDefault();
            fireAndForget(submit(), 'contacts.add');
          }}
        >
          <ActionDialogShell.Body>
            <ActionDialogShell.Header>
              <ActionDialogShell.Title>
                {t('contacts.add')}
              </ActionDialogShell.Title>
              <ActionDialogShell.Description>
                {t('contacts.addHint')}
              </ActionDialogShell.Description>
            </ActionDialogShell.Header>
            <TextField
              value={email()}
              onChange={(value) => {
                setEmail(value);
                setFailure(undefined);
              }}
              validationState={invalid() ? 'invalid' : 'valid'}
            >
              <TextField.Label>{t('contacts.email')}</TextField.Label>
              <TextField.Input
                type="email"
                inputMode="email"
                autocomplete="off"
                placeholder="name@example.com"
                readOnly={pending()}
                autofocus
              />
              <TextField.ErrorMessage>
                {failureMessage()}
              </TextField.ErrorMessage>
            </TextField>
            <TextField value={name()} onChange={setName}>
              <TextField.Label>{t('contacts.name')}</TextField.Label>
              <TextField.Input autocomplete="off" readOnly={pending()} />
              <TextField.Description>
                {t('contacts.nameHint')}
              </TextField.Description>
            </TextField>
            <Show when={failure() && !invalid()}>
              <p role="alert" class="text-xs text-failure">
                {failureMessage()}
              </p>
            </Show>
          </ActionDialogShell.Body>
          <ActionDialogShell.Footer>
            <Button
              type="button"
              variant="ghost"
              disabled={pending()}
              onClick={() => changeOpen(false)}
            >
              {t('common.cancel')}
            </Button>
            <Button
              type="submit"
              variant="primary"
              disabled={pending() || email().trim() === ''}
            >
              {pending() ? t('contacts.adding') : t('contacts.add')}
            </Button>
          </ActionDialogShell.Footer>
        </form>
      </ActionDialogShell>
    </Dialog>
  );
}
