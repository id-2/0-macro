import { ROX_EMAIL_SIGNATURE } from '@app/features/email-compose/core/constants';
import { t } from '@app/lib/i18n';
import { Tooltip } from '@ui';
import { Show } from 'solid-js';

interface RoxSignatureButtonProps {
  signature?: string;
  visible: boolean;
  onUpgrade?: () => void;
}

export const RoxSignatureButton = (props: RoxSignatureButtonProps) => {
  return (
    <Show when={props.visible}>
      <Tooltip label={t('mailCompose.removeWatermark')}>
        <button
          type="button"
          class="hover:bg-hover pointer-events-auto"
          tabindex={-1}
          // The text area uses non delegated events to capture on click and restore focus
          // to the editor. We want to capture the click here so we can open the paywall.
          // That's why we use `on:click` instead of `onClick`
          on:click={(e) => {
            e.stopImmediatePropagation();
            props.onUpgrade?.();
          }}
        >
          {props.signature ?? ROX_EMAIL_SIGNATURE}
        </button>
      </Tooltip>
    </Show>
  );
};
