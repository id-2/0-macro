import { t } from '@app/lib/i18n';
import { Button, ToggleSwitch } from '@ui';
import { Skeleton } from '@ui/components/Skeleton';
import { Match, Switch } from 'solid-js';
import { SettingsRow } from '../primitives';

/**
 * A saved on/off preference. Until its value is known it shows no switch: an
 * unchecked one would read as "off".
 */
export function PreferenceSwitchRow(props: {
  label: string;
  /** What the current value means for the person. */
  description: string;
  /** The saved value, or undefined while it isn't known. */
  value: boolean | undefined;
  loading: boolean;
  onRetry: () => void;
  onChange: (enabled: boolean) => void;
}) {
  return (
    <SettingsRow
      label={props.label}
      description={props.description}
      stackOnNarrow={!props.loading && props.value === undefined}
    >
      <Switch>
        <Match when={props.value !== undefined}>
          <ToggleSwitch
            size="md"
            label={props.label}
            labelClass="sr-only"
            checked={props.value ?? false}
            onChange={props.onChange}
          />
        </Match>
        <Match when={props.loading}>
          <Skeleton.Root label={t('aiStudio.loadingSetting')}>
            <Skeleton.Box radius="full" class="h-5 w-9" />
          </Skeleton.Root>
        </Match>
        <Match when={true}>
          <span class="text-sm text-ink-muted" role="status">
            {t('aiStudio.settingLoadFailed')}
          </span>
          <Button variant="ghost" size="sm" onClick={props.onRetry}>
            {t('aiStudio.retry')}
          </Button>
        </Match>
      </Switch>
    </SettingsRow>
  );
}
