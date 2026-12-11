import IconApple from '@icon/macro-apple.svg';
import ArrowRight from '@icon/system/regular/arrow-right.svg';
import { Show } from 'solid-js';
import { entryCopy } from './entry-copy';
import { AuthButton } from './form-fields';

export function LoginPicker(props: {
  /** Sign in with Apple is required for App Store review and iOS-only. */
  showApple: boolean;
  onApple: () => void;
  onEmail: () => void;
}) {
  const copy = () => entryCopy();
  return (
    <div class="flex flex-col gap-3">
      <AuthButton
        autofocus
        onClick={props.onEmail}
        aria-label={copy().continueEmail}
        title={copy().continueEmail}
      >
        <ArrowRight class="size-6 shrink-0" aria-hidden="true" />
      </AuthButton>
      <Show when={props.showApple}>
        <AuthButton variant="secondary" onClick={props.onApple}>
          <IconApple
            viewBox="0 0 24 24"
            class="size-5 shrink-0"
            aria-hidden="true"
          />
          {copy().continueApple}
        </AuthButton>
      </Show>
    </div>
  );
}
