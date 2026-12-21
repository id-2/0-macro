/**
 * App-wide banner while safe mode is on. Drawn whenever the server reports a
 * record or the tab runs with `?safe=1`, whatever the surfaces flag says, so
 * the way out is always visible. Leaving goes through a confirmation.
 */
import { t } from '@app/lib/i18n';
import type { SafeModeDto } from '@queries/extensions/types';
import { Button, ConfirmDialog } from '@ui';
import { createSignal, For, Show } from 'solid-js';

function reasonText(record: SafeModeDto | undefined): string {
  switch (record?.reason) {
    case 'launch':
      return t('extensionHost.safeModeLaunch');
    case 'crash_loop':
      return t('extensionHost.safeModeCrashLoop');
    case 'agent':
      return t('extensionHost.safeModeAgent');
    case 'manual':
      return t('extensionHost.safeModeManual');
    default:
      return t('extensionHost.safeModeTab');
  }
}

export function SafeModeBanner(props: {
  /** The server record, if any. */
  record: SafeModeDto | undefined;
  /** `?safe=1` in this tab. */
  tabOnly: boolean;
  /** Leave safe mode on the server; rejects on failure. */
  onExit: () => Promise<void>;
  /** Disable a suspect package and then leave safe mode; rejects on failure. */
  onDisableSuspectAndExit?: (packageId: string) => Promise<void>;
  /** Leave the tab-only safe mode. */
  onExitTab: () => void;
}) {
  const [confirming, setConfirming] = createSignal(false);
  const [pending, setPending] = createSignal(false);
  const [failed, setFailed] = createSignal(false);
  const suspects = () => props.record?.suspects ?? [];

  const disableSuspect = (packageId: string) => {
    if (!props.onDisableSuspectAndExit) return;
    setPending(true);
    setFailed(false);
    props
      .onDisableSuspectAndExit(packageId)
      .catch(() => setFailed(true))
      .finally(() => setPending(false));
  };

  return (
    <Show when={props.record !== undefined || props.tabOnly}>
      <div
        role="status"
        data-safe-mode-banner
        class="fixed inset-x-0 top-0 z-modal-overlay flex flex-wrap items-center justify-center gap-2 bg-ink px-4 py-1.5 text-xs text-panel"
      >
        <span class="font-medium">{reasonText(props.record)}</span>
        <Show when={suspects().length > 0}>
          <span class="truncate opacity-80">
            {t('extensionHost.safeModeSuspect', {
              names: suspects().join(', '),
            })}
          </span>
        </Show>
        <Show
          when={props.record !== undefined && props.onDisableSuspectAndExit}
        >
          <For each={suspects()}>
            {(suspectId) => (
              <Button
                size="sm"
                variant="secondary"
                disabled={pending()}
                onClick={() => disableSuspect(suspectId)}
              >
                {t('extensions.safeModeDisableSuspectAndExit', {
                  id: suspectId,
                })}
              </Button>
            )}
          </For>
        </Show>
        <Show when={failed()}>
          <span>{t('extensionHost.safeModeExitFailed')}</span>
        </Show>
        <Button
          size="sm"
          variant="secondary"
          onClick={() => {
            if (props.record === undefined) props.onExitTab();
            else setConfirming(true);
          }}
        >
          {t('extensionHost.safeModeExit')}
        </Button>
      </div>
      <ConfirmDialog
        open={confirming()}
        onOpenChange={setConfirming}
        title={t('extensionHost.safeModeExitTitle')}
        body={t('extensionHost.safeModeExitBody')}
        confirmLabel={t('extensionHost.safeModeExitConfirm')}
        pending={pending()}
        onConfirm={() => {
          setPending(true);
          setFailed(false);
          props
            .onExit()
            .then(() => setConfirming(false))
            .catch(() => setFailed(true))
            .finally(() => setPending(false));
        }}
      />
    </Show>
  );
}
