import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button, Input } from '@ui';
import { createSignal, createUniqueId, Show } from 'solid-js';
import { MAX_LAYOUT_NAME_LENGTH } from '../core/workspace-layout';

/** Names a new layout, or renames one when it starts with a name. */
export function LayoutNameForm(props: {
  label: string;
  submitLabel: string;
  name?: string;
  autofocus?: boolean;
  pending: boolean;
  isTaken: (name: string) => boolean;
  /** Resolves true once saved, so the field can clear for the next name. */
  onSubmit: (name: string) => Promise<boolean>;
  onCancel?: () => void;
}) {
  const errorId = createUniqueId();
  const [name, setName] = createSignal(props.name ?? '');
  const taken = () => name().trim() !== '' && props.isTaken(name());
  const submit = async () => {
    if (props.pending || taken() || !name().trim()) return;
    if (await props.onSubmit(name().trim())) setName('');
  };

  return (
    <form
      class="flex flex-col gap-1.5"
      onSubmit={(event) => {
        event.preventDefault();
        fireAndForget(submit(), 'workspace-layouts');
      }}
      onKeyDown={(event) => {
        if (event.key !== 'Escape' || !props.onCancel) return;
        // Leaves the rename, not the dialog around it.
        event.preventDefault();
        event.stopPropagation();
        props.onCancel();
      }}
    >
      <div class="flex items-center gap-2">
        <Input
          ref={(input) => {
            if (props.autofocus) queueMicrotask(() => input.select());
          }}
          class="flex-1"
          aria-label={props.label}
          aria-invalid={taken()}
          aria-describedby={taken() ? errorId : undefined}
          placeholder={props.label}
          value={name()}
          maxLength={MAX_LAYOUT_NAME_LENGTH}
          disabled={props.pending}
          onInput={(event) => setName(event.currentTarget.value)}
        />
        <Show when={props.onCancel}>
          {(cancel) => (
            <Button
              variant="ghost"
              disabled={props.pending}
              onClick={() => cancel()()}
            >
              {t('common.cancel')}
            </Button>
          )}
        </Show>
        <Button
          type="submit"
          variant="primary"
          disabled={props.pending || taken() || !name().trim()}
        >
          {props.submitLabel}
        </Button>
      </div>
      <Show when={taken()}>
        <p id={errorId} role="alert" class="text-xs text-failure-ink">
          {t('workspaceLayouts.nameTaken')}
        </p>
      </Show>
    </form>
  );
}
