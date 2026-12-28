import { t } from '@app/lib/i18n';
import { ToggleSwitch } from '@ui';
import { Show } from 'solid-js';
import type { ExtensionDetails } from '../../core/types';

/**
 * On/off in the managed profile. It shows the service's state; flipping it
 * opens the change plan, and only an applied plan moves it (K8).
 */
export function EnabledSwitch(props: {
  details: ExtensionDetails;
  name: string;
  busy: boolean;
  onChange: (enabled: boolean) => void;
}) {
  const state = () => props.details.state;
  return (
    <Show when={state()?.installed && !props.details.listing.revocation}>
      <ToggleSwitch
        size="md"
        checked={state()?.enabled ?? false}
        disabled={props.busy}
        onChange={(enabled: boolean) => props.onChange(enabled)}
        label={t('extensions.enabledToggle', { name: props.name })}
        labelClass="sr-only"
      />
      <span aria-hidden="true" class="text-sm text-ink">
        {state()?.enabled
          ? t('extensions.enabledHere')
          : t('extensions.disabledHere')}
      </span>
    </Show>
  );
}
