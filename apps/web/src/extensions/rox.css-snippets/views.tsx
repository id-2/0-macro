// SolidJS settings view for `rox.css-snippets`.
import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Card,
  Input,
  ToggleSwitch,
  useHostSetting,
} from '@rox-one/extension-sdk/ui';
import { createSignal, For, Show } from 'solid-js';
import {
  buildSnippetTokens,
  DEFAULT_SNIPPETS_SETTINGS,
  isSafeSnippetValue,
  normalizeSnippetsSettings,
  SNIPPET_DESCRIPTORS,
} from './model';

export function SettingsPage(props: ComponentProps) {
  const rounded = useHostSetting<boolean>(
    props.host,
    'rounded-bubbles',
    DEFAULT_SNIPPETS_SETTINGS.roundedBubbles
  );
  const compact = useHostSetting<boolean>(
    props.host,
    'compact-density',
    DEFAULT_SNIPPETS_SETTINGS.compactDensity
  );
  const framed = useHostSetting<boolean>(
    props.host,
    'framed-bubbles',
    DEFAULT_SNIPPETS_SETTINGS.framedBubbles
  );
  const crispCode = useHostSetting<boolean>(
    props.host,
    'crisp-code-radius',
    DEFAULT_SNIPPETS_SETTINGS.crispCodeRadius
  );
  const customRadius = useHostSetting<string>(
    props.host,
    'custom-radius',
    DEFAULT_SNIPPETS_SETTINGS.customRadius
  );
  const [draftRadius, setDraftRadius] = createSignal(customRadius.value());
  const [invalidCustom, setInvalidCustom] = createSignal(false);

  const toggleState = (
    key: (typeof SNIPPET_DESCRIPTORS)[number]['key']
  ): { get: () => boolean; set: (next: boolean) => Promise<void> } => {
    if (key === 'rounded-bubbles') {
      return { get: rounded.value, set: rounded.set };
    }
    if (key === 'compact-density') {
      return { get: compact.value, set: compact.set };
    }
    if (key === 'framed-bubbles') {
      return { get: framed.value, set: framed.set };
    }
    return { get: crispCode.value, set: crispCode.set };
  };

  const handleCustomInput = (raw: string) => {
    setDraftRadius(raw);
    const trimmed = raw.trim();
    if (trimmed.length === 0) {
      setInvalidCustom(false);
      void customRadius.set('');
      return;
    }
    if (!isSafeSnippetValue(trimmed)) {
      setInvalidCustom(true);
      return;
    }
    setInvalidCustom(false);
    void customRadius.set(trimmed);
  };

  const activeTokens = () =>
    buildSnippetTokens(
      normalizeSnippetsSettings({
        'rounded-bubbles': rounded.value(),
        'compact-density': compact.value(),
        'framed-bubbles': framed.value(),
        'crisp-code-radius': crispCode.value(),
        'custom-radius': customRadius.value(),
      })
    );

  const tokenEntries = () =>
    Object.entries(activeTokens()).filter(
      (entry): entry is [string, string] => typeof entry[1] === 'string'
    );

  return (
    <section
      class="flex flex-col gap-3 text-sm text-ink"
      data-testid="css-snippets-settings"
    >
      <Card variant="outlined">
        <Card.Header>
          <Card.Title>{props.host.ui.t('panel_settings')}</Card.Title>
          <Card.Description>
            {props.host.ui.t('help_overview')}
          </Card.Description>
        </Card.Header>
        <Card.Body class="flex flex-col gap-3">
          <div class="flex flex-col gap-2">
            <For each={SNIPPET_DESCRIPTORS}>
              {(snippet) => {
                const state = toggleState(snippet.key);
                return (
                  <div class="flex flex-col gap-1 rounded-lg border border-edge-muted bg-surface p-2.5">
                    <div class="flex items-center justify-between gap-2">
                      <ToggleSwitch
                        size="md"
                        checked={state.get()}
                        label={props.host.ui.t(snippet.labelKey)}
                        onChange={(checked: boolean) => {
                          void state.set(checked);
                        }}
                      />
                      <Badge variant="outline" size="xs">
                        {snippet.token}
                      </Badge>
                    </div>
                    <p class="text-xs text-ink-muted">
                      {props.host.ui.t(snippet.descriptionKey)}
                    </p>
                  </div>
                );
              }}
            </For>
          </div>

          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink-muted">
              {props.host.ui.t('setting_custom-radius_label')}
            </span>
            <Input
              value={draftRadius()}
              placeholder={props.host.ui.t('ui_custom_radius_placeholder')}
              aria-label={props.host.ui.t('setting_custom-radius_label')}
              onInput={(
                event: InputEvent & { currentTarget: HTMLInputElement }
              ) => handleCustomInput(event.currentTarget.value)}
            />
            <Show when={invalidCustom()}>
              <p
                role="alert"
                data-testid="css-snippets-error"
                class="text-xs text-failure"
              >
                {props.host.ui.t('error_unsafe_value')}
              </p>
            </Show>
          </div>

          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink-muted">
              {props.host.ui.t('ui_tokens_heading')}
            </span>
            <For each={tokenEntries()}>
              {([name, value]) => (
                <div class="flex items-center justify-between gap-2 border-b border-edge-muted py-1 text-xs">
                  <code class="text-ink">{name}</code>
                  <code class="text-ink-muted">{value}</code>
                </div>
              )}
            </For>
          </div>
        </Card.Body>
      </Card>
    </section>
  );
}
