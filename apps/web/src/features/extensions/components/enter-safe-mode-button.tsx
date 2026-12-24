import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { extensionsClient } from '@queries/extensions/client';
import { invalidateExtensionState } from '@queries/extensions/queries';
import { Button, ConfirmDialog } from '@ui';
import { createSignal, Show } from 'solid-js';

/**
 * Manual safe mode trigger in Extensions chrome (U9).
 * Entering safe mode narrows rights and turns off every extension until the
 * person exits from the safe mode banner.
 */
export function EnterSafeModeButton() {
  const [open, setOpen] = createSignal(false);
  const [pending, setPending] = createSignal(false);
  const [failed, setFailed] = createSignal(false);

  async function confirmEnter() {
    setPending(true);
    setFailed(false);
    const result = await extensionsClient.enterSafeMode({
      reason: 'manual',
      suspects: [],
    });
    if (result.isOk()) {
      await invalidateExtensionState({ broadcast: true });
      setOpen(false);
    } else {
      setFailed(true);
    }
    setPending(false);
  }

  return (
    <>
      <Button
        type="button"
        size="sm"
        variant="secondary"
        data-testid="enter-safe-mode-button"
        onClick={() => {
          setFailed(false);
          setOpen(true);
        }}
      >
        {t('extensions.safeModeEnter')}
      </Button>
      <ConfirmDialog
        open={open()}
        onOpenChange={setOpen}
        title={t('extensions.safeModeEnterTitle')}
        body={t('extensions.safeModeEnterBody')}
        confirmLabel={t('extensions.safeModeEnterConfirm')}
        pending={pending()}
        onConfirm={() => fireAndForget(confirmEnter(), 'extensions')}
      />
      <Show when={failed()}>
        <span role="alert" class="text-xs text-failure">
          {t('extensions.safeModeEnterFailed')}
        </span>
      </Show>
    </>
  );
}
