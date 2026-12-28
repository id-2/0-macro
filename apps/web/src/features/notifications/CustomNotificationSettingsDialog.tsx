import { t } from '@app/lib/i18n';
import {
  ActionDialogShell,
  Button,
  Checkbox,
  Dialog,
  type ManagedDialogProps,
  openDialog,
  RadioGroup,
  SecretInput,
  TextField,
} from '@ui';
import { createSignal, For, Match, Show, Switch } from 'solid-js';
import { match } from 'ts-pattern';
import { notificationKindLabel } from './components/notification-settings-labels';
import {
  type AlertRelayConfig,
  type AlertRelayMode,
  DEFAULT_ALERT_RELAY_CONFIG,
  validateAlertRelayConfig,
} from './core/alert-relay';
import {
  kindsFor,
  type NotificationSettingKind,
  type NotificationSettingsSubject,
} from './core/notification-kinds';

type CustomNotificationSettingsProps = {
  subject: NotificationSettingsSubject;
  /** The channel, section or session the settings are for. */
  targetName: string;
  enabled: ReadonlySet<NotificationSettingKind>;
  /** Where a channel's settings come from: "This channel" or "Inherited from …". */
  source?: string;
  onSave: (kinds: ReadonlySet<NotificationSettingKind>) => void;
  /** Optional opt-in alert relay state for Telegram or HTTPS webhook delivery. */
  alertRelay?: AlertRelayConfig;
  /** Optional persistence handler for alert relay settings. */
  onSaveAlertRelay?: (config: AlertRelayConfig) => void;
};

function CustomNotificationSettingsDialog(
  props: ManagedDialogProps & CustomNotificationSettingsProps
) {
  const initialRelay = props.alertRelay ?? DEFAULT_ALERT_RELAY_CONFIG;
  const [kinds, setKinds] = createSignal<NotificationSettingKind[]>(
    kindsFor(props.subject).filter((kind) => props.enabled.has(kind))
  );
  const [relayEnabled, setRelayEnabled] = createSignal(initialRelay.enabled);
  const [relayMode, setRelayMode] = createSignal<AlertRelayMode>(
    initialRelay.mode
  );
  const [webhookUrl, setWebhookUrl] = createSignal(initialRelay.webhookUrl);
  const [telegramTokenInput, setTelegramTokenInput] = createSignal('');
  const [telegramChatId, setTelegramChatId] = createSignal(
    initialRelay.telegramChatId ?? ''
  );
  const [includePreview, setIncludePreview] = createSignal(
    Boolean(initialRelay.includePreview)
  );
  const [relayError, setRelayError] = createSignal<string>();

  const relaySupported = () => Boolean(props.onSaveAlertRelay);

  const toggle = (kind: NotificationSettingKind, checked: boolean) =>
    setKinds((current) =>
      checked
        ? [...current, kind]
        : current.filter((existing) => existing !== kind)
    );

  const buildRelayConfig = (): AlertRelayConfig => {
    const typedToken = telegramTokenInput().trim();
    const preservedToken = typedToken || initialRelay.telegramBotToken;
    return {
      enabled: relayEnabled(),
      mode: relayMode(),
      webhookUrl: webhookUrl().trim(),
      ...(preservedToken ? { telegramBotToken: preservedToken } : {}),
      ...(telegramChatId().trim()
        ? { telegramChatId: telegramChatId().trim() }
        : {}),
      includePreview: includePreview(),
    };
  };

  const save = () => {
    if (props.onSaveAlertRelay) {
      const nextRelay = buildRelayConfig();
      const check = validateAlertRelayConfig(nextRelay);
      if (!check.ok) {
        setRelayError(relayIssue(check.field));
        return;
      }
      setRelayError(undefined);
      props.onSaveAlertRelay(nextRelay);
    }
    props.onSave(new Set(kinds()));
    props.onOpenChange(false);
  };

  return (
    <Dialog
      open={props.open}
      onOpenChange={props.onOpenChange}
      position="center"
      class="w-full max-w-sm"
    >
      <form
        onSubmit={(event) => {
          event.preventDefault();
          save();
        }}
      >
        <ActionDialogShell>
          <ActionDialogShell.Body>
            <ActionDialogShell.Header>
              <ActionDialogShell.Title>
                {t('channelSections.customNotificationsTitle')}
              </ActionDialogShell.Title>
              <ActionDialogShell.Description>
                {t('channelSections.customNotificationsDescription', {
                  name: props.targetName,
                })}
              </ActionDialogShell.Description>
            </ActionDialogShell.Header>
            <Show when={props.source}>
              {(source) => (
                <div
                  class="px-2 text-xs text-ink-muted"
                  data-notification-settings-source
                >
                  {source()}
                </div>
              )}
            </Show>
            <div class="flex flex-col">
              <For each={kindsFor(props.subject)}>
                {(kind) => (
                  <Checkbox
                    class="flex w-full gap-2 rounded-lg px-2 py-2 not-touch:hover:bg-hover"
                    checked={kinds().includes(kind)}
                    onChange={(checked) => toggle(kind, checked)}
                  >
                    <Checkbox.Control />
                    <Checkbox.Label class="text-sm">
                      {notificationKindLabel(kind)}
                    </Checkbox.Label>
                  </Checkbox>
                )}
              </For>
            </div>
            <div
              class="space-y-3 border-t border-edge-divider px-2 pt-3"
              data-alert-relay-section
            >
              <div class="space-y-1">
                <Checkbox
                  checked={relayEnabled()}
                  disabled={!relaySupported()}
                  onChange={(checked) => {
                    setRelayEnabled(checked);
                    setRelayError(undefined);
                  }}
                >
                  <Checkbox.Control />
                  <Checkbox.Label class="text-sm">
                    {t('settingsRelay.title')}
                  </Checkbox.Label>
                </Checkbox>
                <Show
                  when={relaySupported()}
                  fallback={
                    <p class="text-xs text-ink-muted">
                      {t('settingsRelay.unavailable')}
                    </p>
                  }
                >
                  <p class="text-xs text-ink-muted">
                    {t('settingsRelay.description')}
                  </p>
                </Show>
              </div>
              <Show when={relaySupported() && relayEnabled()}>
                <div class="space-y-3">
                  <RadioGroup
                    aria-label={t('settingsRelay.destination')}
                    size="sm"
                    value={relayMode()}
                    onChange={(value) => {
                      setRelayMode(
                        value === 'telegram' ? 'telegram' : 'webhook'
                      );
                      setRelayError(undefined);
                    }}
                    class="flex-row gap-4"
                  >
                    <RadioGroup.Item value="webhook">
                      <RadioGroup.ItemControl />
                      <RadioGroup.ItemLabel class="text-xs text-ink">
                        {t('settingsRelay.webhook')}
                      </RadioGroup.ItemLabel>
                    </RadioGroup.Item>
                    <RadioGroup.Item value="telegram">
                      <RadioGroup.ItemControl />
                      <RadioGroup.ItemLabel class="text-xs text-ink">
                        Telegram
                      </RadioGroup.ItemLabel>
                    </RadioGroup.Item>
                  </RadioGroup>
                  <Switch>
                    <Match when={relayMode() === 'webhook'}>
                      <TextField
                        value={webhookUrl()}
                        onChange={(value) => {
                          setWebhookUrl(value);
                          setRelayError(undefined);
                        }}
                      >
                        <TextField.Label>
                          {t('settingsRelay.webhookUrl')}
                        </TextField.Label>
                        <TextField.Input
                          type="url"
                          placeholder="https://hooks.example.com/alerts"
                        />
                      </TextField>
                    </Match>
                    <Match when={relayMode() === 'telegram'}>
                      <div class="space-y-2">
                        <div class="grid gap-1.5">
                          <span class="text-xs font-medium text-ink">
                            {t('settingsRelay.botToken')}
                          </span>
                          <SecretInput
                            value={telegramTokenInput()}
                            onValueChange={(value) => {
                              setTelegramTokenInput(value);
                              setRelayError(undefined);
                            }}
                            autocomplete="off"
                            saved={Boolean(initialRelay.telegramBotToken)}
                            placeholder="123456:ABCDEF..."
                            aria-label={t('settingsRelay.telegramToken')}
                          />
                        </div>
                        <TextField
                          value={telegramChatId()}
                          onChange={(value) => {
                            setTelegramChatId(value);
                            setRelayError(undefined);
                          }}
                        >
                          <TextField.Label>
                            {t('settingsRelay.chatId')}
                          </TextField.Label>
                          <TextField.Input placeholder="-1001234567890" />
                        </TextField>
                      </div>
                    </Match>
                  </Switch>
                  <Checkbox
                    checked={includePreview()}
                    onChange={setIncludePreview}
                  >
                    <Checkbox.Control />
                    <Checkbox.Label class="text-xs text-ink-muted">
                      {t('settingsRelay.includePreview')}
                    </Checkbox.Label>
                  </Checkbox>
                  <Show when={relayError()}>
                    <p role="alert" class="text-xs text-failure">
                      {relayError()}
                    </p>
                  </Show>
                </div>
              </Show>
            </div>
          </ActionDialogShell.Body>
          <ActionDialogShell.Footer>
            <Button
              type="button"
              variant="ghost"
              onClick={() => props.onOpenChange(false)}
            >
              {t('common.cancel')}
            </Button>
            <Button type="submit" variant="primary">
              {t('channelSections.customNotificationsSave')}
            </Button>
          </ActionDialogShell.Footer>
        </ActionDialogShell>
      </form>
    </Dialog>
  );
}

/** The subject's notification kinds as checkboxes, saved together as a full set. */
export function openCustomNotificationSettings(
  props: CustomNotificationSettingsProps
) {
  openDialog(CustomNotificationSettingsDialog, props);
}

function relayIssue(
  field: 'webhookUrl' | 'telegramBotToken' | 'telegramChatId'
): string {
  return match(field)
    .with('webhookUrl', () => t('settingsRelay.webhookInvalid'))
    .with('telegramBotToken', () => t('settingsRelay.tokenInvalid'))
    .with('telegramChatId', () => t('settingsRelay.chatInvalid'))
    .exhaustive();
}
