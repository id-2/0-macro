import { formatLocale, t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import { ThrownResultError } from '@core/util/result';
import ArrowLeftIcon from '@icon/system/regular/arrow-left.svg';
import KeyIcon from '@icon/system/regular/key.svg';
import {
  useCursorApiKeyStatusQuery,
  useDisconnectCursorApiKey,
  useSaveCursorApiKey,
} from '@queries/auth/cursor-api-key';
import { Button, confirmDialog, SecretInput } from '@ui';
import { createSignal, Show } from 'solid-js';
import cursorApiKeysScreenshot from './assets/cursor-api-keys.png';
import { CursorDefaultModel } from './components/cursor-default-model';
import {
  SetupField,
  SetupLink,
  SetupStep,
} from './components/runtime-setup-steps';
import { SettingsSelectSkeleton } from './components/settings-skeletons';
import {
  CURSOR_KEY_PREFIX,
  cursorKeyFormatError,
  isCursorApiKey,
} from './core/cursor-api-key';
import { SettingsPage, SettingsSurface } from './primitives';

const CURSOR_API_KEYS_URL = 'https://cursor.com/dashboard/api';

function failureMessage(error: unknown, fallback: string): string {
  return (error instanceof ThrownResultError && error.message) || fallback;
}

/**
 * Guided Cursor connection: where to create the key, a field to paste it, and
 * the default model once Cursor answers. Also the manage page once connected.
 */
export function CursorConnectPage(props: { onClose: () => void }) {
  const status = useCursorApiKeyStatusQuery();
  const saveKey = useSaveCursorApiKey();
  const disconnect = useDisconnectCursorApiKey();
  const [apiKey, setApiKey] = createSignal('');
  const loaded = () => status.isSuccess && !status.isPlaceholderData;
  const connected = () =>
    status.isSuccess && !status.isPlaceholderData
      ? status.data.registered
      : false;
  // The field mounts once status loads; focus it then, without scrolling the
  // guide's first step out of view.
  const focusOnMount = (input: HTMLInputElement) =>
    queueMicrotask(() => input.focus({ preventScroll: true }));

  const connect = async () => {
    const key = apiKey().trim();
    if (!key || saveKey.isPending) return;
    if (!isCursorApiKey(key)) {
      toast.failure(cursorKeyFormatError());
      return;
    }
    try {
      await saveKey.mutateAsync(key);
      setApiKey('');
      toast.success(t('settingsMachines.cursorConnected'));
    } catch (error) {
      toast.failure(
        failureMessage(error, t('settingsMachines.cursorSaveFailed'))
      );
    }
  };

  const disconnectCursor = async () => {
    if (disconnect.isPending) return;
    const confirmed = await confirmDialog({
      title: t('settingsMachines.cursorDisconnectTitle'),
      body: t('settingsMachines.cursorDisconnectBody'),
      confirmLabel: t('settingsMachines.disconnect'),
      tone: 'danger',
    });
    if (!confirmed || disconnect.isPending) return;
    try {
      await disconnect.mutateAsync();
    } catch (error) {
      toast.failure(
        failureMessage(error, t('settingsMachines.cursorDisconnectFailed'))
      );
    }
  };

  return (
    <SettingsPage
      title={connected() ? 'Cursor' : t('settingsMachines.connectCursor')}
      showTitleInSheet
      description={t('settingsMachines.connectCursorDescription')}
      actions={
        <Button variant="ghost" size="sm" onClick={props.onClose}>
          <ArrowLeftIcon class="size-3 touch:size-6 shrink-0 pointer-events-none" />
          {t('settingsMachines.back')}
        </Button>
      }
    >
      <section aria-label={t('settingsMachines.connectCursor')}>
        <SettingsSurface class="@container p-6">
          <form
            onSubmit={(event) => {
              event.preventDefault();
              fireAndForget(connect(), 'cursor-connect');
            }}
          >
            <ol
              aria-label={t('settingsMachines.cursorSteps')}
              class="list-none"
            >
              <SetupStep
                number={1}
                title={t('settingsMachines.cursorCreateKey')}
              >
                <p>{t('settingsMachines.cursorCreateKeyHelp')}</p>
                <img
                  src={cursorApiKeysScreenshot}
                  alt={t('settingsMachines.cursorKeysImage')}
                  width={1200}
                  height={145}
                  class="block h-auto w-full rounded-[10px] border border-ink/10"
                />
                <SetupLink href={CURSOR_API_KEYS_URL}>
                  {t('settingsMachines.cursorOpenKeys')}
                </SetupLink>
              </SetupStep>
              <SetupStep
                number={2}
                title={t('settingsMachines.cursorPasteKey')}
              >
                <p>{t('settingsMachines.cursorKeyUse')}</p>
                <Show
                  when={loaded()}
                  fallback={
                    <Show
                      when={status.isError}
                      fallback={
                        <SettingsSelectSkeleton
                          label={t('settingsMachines.cursorLoading')}
                        />
                      }
                    >
                      <p class="text-xs">
                        {t('settingsMachines.cursorLoadFailed')}
                      </p>
                    </Show>
                  }
                >
                  <Show
                    when={connected()}
                    fallback={
                      <div class="flex flex-col gap-1.5">
                        <label
                          for="cursor-api-key"
                          class="text-xs font-medium text-ink"
                        >
                          {t('settingsMachines.apiKey')}
                        </label>
                        <SecretInput
                          ref={focusOnMount}
                          id="cursor-api-key"
                          aria-describedby="cursor-api-key-help"
                          size="lg"
                          autocomplete="new-password"
                          icon={<KeyIcon />}
                          placeholder={`${CURSOR_KEY_PREFIX}…`}
                          value={apiKey()}
                          disabled={saveKey.isPending}
                          onValueChange={setApiKey}
                        />
                        <p
                          id="cursor-api-key-help"
                          class="text-xs text-ink-extra-muted"
                        >
                          {t('settingsMachines.cursorKeyRemovable')}
                        </p>
                      </div>
                    }
                  >
                    <div class="flex flex-wrap items-center gap-3">
                      <span class="inline-flex h-5 shrink-0 items-center whitespace-nowrap rounded-md bg-success-bg px-2 text-[11px]/none font-medium text-success">
                        {t('settingsMachines.connected')}
                      </span>
                      <Show when={status.data?.updatedAt}>
                        {(updatedAt) => (
                          <span class="text-xs text-ink-muted">
                            {t('settingsMachines.cursorKeySaved', {
                              date: new Date(updatedAt()).toLocaleDateString(
                                formatLocale()
                              ),
                            })}
                          </span>
                        )}
                      </Show>
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        class="ml-auto text-negative"
                        disabled={disconnect.isPending}
                        onClick={() =>
                          fireAndForget(disconnectCursor(), 'cursor-connect')
                        }
                      >
                        {t('settingsMachines.disconnect')}
                      </Button>
                    </div>
                  </Show>
                </Show>
              </SetupStep>
              <SetupStep
                number={3}
                title={t('settingsMachines.cursorChooseModel')}
              >
                <p>{t('settingsMachines.cursorChooseModelHelp')}</p>
                <div class="flex flex-col gap-1.5">
                  <span class="text-xs font-medium text-ink">
                    {t('settingsMachines.defaultModel')}
                  </span>
                  <Show
                    when={connected()}
                    fallback={
                      <SetupField class="text-sm text-ink-muted">
                        <span aria-disabled="true">
                          {t('settingsMachines.cursorModelLocked')}
                        </span>
                      </SetupField>
                    }
                  >
                    <CursorDefaultModel triggerClass="flex w-full items-center justify-between gap-2 rounded-lg border border-edge-muted bg-ink/[0.025] px-3 py-2 text-left text-sm text-ink outline-none transition-colors hover:border-ink/20 focus-visible:border-accent data-expanded:border-accent" />
                  </Show>
                  <p class="text-xs text-ink-extra-muted">
                    {t('settingsMachines.cursorModelFallback')}
                  </p>
                </div>
              </SetupStep>
            </ol>
            <div class="mt-6 flex justify-end gap-2 border-t border-edge-muted pt-4">
              <Show
                when={connected()}
                fallback={
                  <>
                    <Button
                      type="button"
                      variant="ghost"
                      size="sm"
                      onClick={props.onClose}
                    >
                      {t('settingsMachines.cancel')}
                    </Button>
                    <Button
                      type="submit"
                      variant="primary"
                      size="sm"
                      disabled={!apiKey().trim() || saveKey.isPending}
                    >
                      {saveKey.isPending
                        ? t('settingsMachines.connecting')
                        : t('settingsMachines.connectCursor')}
                    </Button>
                  </>
                }
              >
                <Button
                  type="button"
                  variant="primary"
                  size="sm"
                  onClick={props.onClose}
                >
                  {t('settingsMachines.done')}
                </Button>
              </Show>
            </div>
          </form>
        </SettingsSurface>
      </section>
    </SettingsPage>
  );
}
