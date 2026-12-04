import { ROX_MAIL_DOMAIN } from '@core/constant/mailbox-handle';
import ArrowLeft from '@icon/system/regular/arrow-left.svg';
import { AuthButton, FormError, FormInput } from './form-fields';

const ADDRESS_SUFFIX = `@${ROX_MAIL_DOMAIN}`;

/** The local part the person chose, shown as their @rox.one address. */
export function AddressForm(props: {
  local: string;
  sending: boolean;
  error?: string;
  onLocalInput: (value: string) => void;
  onSubmit: () => void;
  onBack: () => void;
}) {
  return (
    <form
      class="flex flex-col gap-3"
      onSubmit={(event) => {
        event.preventDefault();
        props.onSubmit();
      }}
    >
      <h2 class="text-base font-medium text-ink">Введите имя пользователя</h2>
      <p id="rox-handle-hint" class="text-xs text-ink-muted leading-snug">
        Ваш почтовый адрес будет оканчиваться на {ADDRESS_SUFFIX}. Можно
        использовать латинские буквы, цифры, точки, дефисы и подчёркивания.
      </p>
      <FormInput
        id="rox-handle"
        type="text"
        placeholder="Ваше имя"
        autocomplete="off"
        value={props.local}
        suffix={ADDRESS_SUFFIX}
        aria-label="Имя пользователя"
        aria-describedby={
          props.error ? 'rox-handle-hint rox-handle-error' : 'rox-handle-hint'
        }
        onInput={props.onLocalInput}
      />
      <FormError id="rox-handle-error" message={props.error} />
      <AuthButton type="submit" disabled={props.sending}>
        Использовать этот адрес
      </AuthButton>
      <AuthButton variant="secondary" onClick={props.onBack}>
        <ArrowLeft class="size-5 shrink-0" />
        Назад
      </AuthButton>
    </form>
  );
}
