// SolidJS views for `rox.theme-check`.
// Consumes pure `ComponentProps` with live `document.documentElement` token reading,
// WCAG AA/AAA contrast auditing, an interactive SDK UI component showcase, and
// a reversible live token preview editor powered by `ColorPicker`.

import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  Checkbox,
  ColorPicker,
  EmptyStatePanel,
  Input,
  ProgressPill,
  Select,
  Slider,
  Tabs,
  ToggleSwitch,
  useHostSetting,
} from '@rox-one/extension-sdk/ui';
import { createSignal, For, onCleanup, Show } from 'solid-js';
import {
  applyPreviewTokensToRoot,
  auditThemeContrast,
  LIVE_TOKEN_NAMES,
  parseColor,
  readLiveDocumentTheme,
  restorePreviewTokensOnRoot,
  rgbaToHex,
  type ThemeV3,
} from './contrast';
import { PreviewController, type ThemeEnvironment } from './preview-controller';

interface SelectOption<T extends string> {
  readonly value: T;
  readonly label: string;
}

const PREVIEW_OWNER = 'theme-check-panel';

export function ThemeCheckPanel(props: ComponentProps) {
  const threshold = useHostSetting<string>(props.host, 'threshold', 'aa-45');
  const applyToApp = useHostSetting<boolean>(
    props.host,
    'apply-preview-to-app',
    false
  );
  const includeLarge = useHostSetting<boolean>(
    props.host,
    'include-large-text',
    true
  );

  const initial = readLiveDocumentTheme();
  const [source, setSource] = createSignal<'live' | 'fallback'>(initial.source);
  const [baseTheme, setBaseTheme] = createSignal<ThemeV3>(initial.theme);
  const [overrides, setOverrides] = createSignal<Record<string, string>>({});
  const [selectedToken, setSelectedToken] = createSignal<string>('accent');
  const [activeTab, setActiveTab] = createSignal<
    'overview' | 'tokens' | 'editor'
  >('overview');
  const [previewActive, setPreviewActive] = createSignal(false);
  const [sampleToggle, setSampleToggle] = createSignal(true);
  const [sampleCheck, setSampleCheck] = createSignal(true);
  const [sampleSlider, setSampleSlider] = createSignal(64);
  const [sampleInput, setSampleInput] = createSignal('');

  const controller = new PreviewController();
  let savedRootProps: Record<string, string> = {};
  const previewEnv: ThemeEnvironment = {
    currentThemeId: initial.theme.id,
    liveMode: initial.theme.mode,
    liveTokens: { ...initial.theme.tokens },
    persisted: {},
  };

  const restoreRoot = () => {
    if (typeof document !== 'undefined') {
      restorePreviewTokensOnRoot(document.documentElement, savedRootProps);
    }
    savedRootProps = {};
  };

  const closePreview = () => {
    controller.forceRestore();
    restoreRoot();
    setPreviewActive(false);
    setOverrides({});
    props.host.ui.toast('ui_preview_restored');
  };

  onCleanup(() => {
    controller.forceRestore();
    restoreRoot();
  });

  const effectiveTheme = (): ThemeV3 => ({
    ...baseTheme(),
    tokens: { ...baseTheme().tokens, ...overrides() },
  });

  const thresholdSetting = (): 'aa-45' | 'aaa-70' =>
    threshold.value() === 'aaa-70' ? 'aaa-70' : 'aa-45';

  const audit = () =>
    auditThemeContrast(
      effectiveTheme(),
      thresholdSetting(),
      includeLarge.value()
    );

  const passCount = () => audit().results.filter((r) => r.pass).length;

  const refreshLiveTokens = () => {
    const next = readLiveDocumentTheme();
    setSource(next.source);
    setBaseTheme(next.theme);
    previewEnv.currentThemeId = next.theme.id;
    previewEnv.liveMode = next.theme.mode;
    previewEnv.liveTokens = { ...next.theme.tokens };
  };

  const selectedHex = () => {
    const raw = effectiveTheme().tokens[selectedToken()] ?? '#2f63d8';
    const parsed = parseColor(raw);
    return parsed ? rgbaToHex(parsed) : '#2f63d8';
  };

  const applyOverrides = (nextOverrides: Record<string, string>) => {
    setOverrides(nextOverrides);
    const candidate: ThemeV3 = {
      ...baseTheme(),
      id: `${baseTheme().id}-preview`,
      tokens: { ...baseTheme().tokens, ...nextOverrides },
    };
    if (applyToApp.value() && typeof document !== 'undefined') {
      if (Object.keys(savedRootProps).length === 0) {
        savedRootProps = applyPreviewTokensToRoot(
          document.documentElement,
          nextOverrides
        );
      } else {
        applyPreviewTokensToRoot(document.documentElement, nextOverrides);
      }
      controller.beginPreview(PREVIEW_OWNER, candidate, previewEnv);
      setPreviewActive(true);
    }
  };

  const onTokenColorChange = (hex: string) => {
    if (!parseColor(hex)) return;
    const nextOverrides = { ...overrides(), [selectedToken()]: hex };
    applyOverrides(nextOverrides);
  };

  const onApplyPreviewNow = () => {
    const current = overrides();
    if (Object.keys(current).length === 0) return;
    const candidate: ThemeV3 = {
      ...baseTheme(),
      id: `${baseTheme().id}-preview`,
      tokens: { ...baseTheme().tokens, ...current },
    };
    if (typeof document !== 'undefined') {
      if (Object.keys(savedRootProps).length === 0) {
        savedRootProps = applyPreviewTokensToRoot(
          document.documentElement,
          current
        );
      } else {
        applyPreviewTokensToRoot(document.documentElement, current);
      }
    }
    controller.beginPreview(PREVIEW_OWNER, candidate, previewEnv);
    setPreviewActive(true);
  };

  const onResetToken = () => {
    const next = { ...overrides() };
    delete next[selectedToken()];
    if (Object.keys(next).length === 0) {
      closePreview();
      return;
    }
    setOverrides(next);
    if (previewActive()) {
      restoreRoot();
      if (typeof document !== 'undefined') {
        savedRootProps = applyPreviewTokensToRoot(
          document.documentElement,
          next
        );
      }
    }
  };

  const tokenOptions = (): SelectOption<string>[] =>
    LIVE_TOKEN_NAMES.map((name) => ({ value: name, label: name }));

  return (
    <section
      data-ext-panel="rox.theme-check/theme-check"
      data-theme-id={effectiveTheme().id}
      data-token-source={source()}
      class="flex flex-col gap-3 p-3"
    >
      <header class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex flex-wrap items-center gap-2">
          <h3 class="text-base font-semibold text-ink">
            {props.host.ui.t('panel_theme_check')}: {effectiveTheme().name}
          </h3>
          <Badge variant="secondary" size="xs">
            {source() === 'live'
              ? props.host.ui.t('ui_source_live')
              : props.host.ui.t('ui_source_fallback')}
          </Badge>
          <Show when={previewActive()}>
            <Badge
              variant="accent"
              size="xs"
              data-testid="theme-preview-active-badge"
            >
              {props.host.ui.t('ui_preview_active')}
            </Badge>
          </Show>
          <ProgressPill
            value={passCount()}
            max={Math.max(1, audit().results.length)}
            label={`${passCount()}/${audit().results.length}`}
          />
        </div>
        <div class="flex flex-wrap items-center gap-1.5">
          <Button
            variant="ghost"
            size="xs"
            data-testid="theme-refresh-btn"
            onClick={refreshLiveTokens}
          >
            {props.host.ui.t('ui_refresh_tokens')}
          </Button>
          <Show when={previewActive() || Object.keys(overrides()).length > 0}>
            <Button
              variant="secondary"
              size="xs"
              data-action="close-preview"
              data-testid="theme-close-preview-btn"
              onClick={closePreview}
            >
              {props.host.ui.t('ui_close_preview')}
            </Button>
          </Show>
        </div>
      </header>

      <Tabs
        aria-label={props.host.ui.t('panel_theme_check')}
        size="sm"
        value={activeTab()}
        onChange={(next: 'overview' | 'tokens' | 'editor') =>
          setActiveTab(next)
        }
        options={[
          { value: 'overview', label: props.host.ui.t('ui_tab_overview') },
          {
            value: 'tokens',
            label: props.host.ui.t('ui_tab_tokens'),
            count: audit().results.length,
          },
          {
            value: 'editor',
            label: props.host.ui.t('ui_tab_editor'),
            count: Object.keys(overrides()).length || undefined,
          },
        ]}
      />

      <Show when={activeTab() === 'overview'}>
        <div class="flex flex-col gap-3">
          <Card variant="outlined" data-section="surfaces">
            <Card.Header class="py-2.5">
              <Card.Title>{props.host.ui.t('ui_surfaces')}</Card.Title>
            </Card.Header>
            <Card.Body class="grid gap-2 py-2.5 sm:grid-cols-2">
              <div
                data-sample-surface="surface-0"
                class="flex items-center justify-between rounded-lg border border-edge-muted bg-surface p-2.5 text-xs text-ink"
              >
                <span>surface-0</span>
                <span class="font-mono text-ink-muted">
                  {effectiveTheme().tokens['surface-0']}
                </span>
              </div>
              <div
                data-sample-surface="surface-1"
                class="flex items-center justify-between rounded-lg border border-edge-muted bg-control p-2.5 text-xs text-ink"
              >
                <span>surface-1</span>
                <span class="font-mono text-ink-muted">
                  {effectiveTheme().tokens['surface-1']}
                </span>
              </div>
            </Card.Body>
          </Card>

          <Card variant="outlined" data-section="problems">
            <Card.Header class="py-2.5">
              <Card.Title>{props.host.ui.t('ui_problems')}</Card.Title>
            </Card.Header>
            <Card.Body class="py-2.5">
              <Show
                when={audit().problems.length > 0}
                fallback={
                  <EmptyStatePanel
                    centered
                    class="py-3"
                    data-status="ok"
                    description={props.host.ui.t('ui_no_problems')}
                  />
                }
              >
                <ul class="flex flex-col gap-1.5">
                  <For each={audit().problems}>
                    {(p) => (
                      <li
                        data-problem-pair={p.pairId}
                        data-ratio={p.ratio ?? 'unparsed'}
                        class="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-failure/30 bg-failure-bg px-2.5 py-1.5 text-xs text-failure"
                      >
                        <strong>{p.pairId}</strong>
                        <span>
                          {p.ratio === null
                            ? props.host.ui.t('error_color_unparsed')
                            : props.host.ui.t('ui_low_contrast', {
                                ratio: p.ratio,
                                threshold: p.required,
                              })}
                        </span>
                      </li>
                    )}
                  </For>
                </ul>
              </Show>
            </Card.Body>
          </Card>

          <Card variant="outlined" data-testid="theme-ui-showcase">
            <Card.Header class="py-2.5">
              <Card.Title>{props.host.ui.t('ui_showcase')}</Card.Title>
            </Card.Header>
            <Card.Body class="flex flex-col gap-3 py-2.5">
              <div class="flex flex-wrap items-center gap-2">
                <Button variant="primary" size="xs">
                  {props.host.ui.t('ui_showcase_button_primary')}
                </Button>
                <Button variant="secondary" size="xs">
                  {props.host.ui.t('ui_showcase_button_secondary')}
                </Button>
                <Button variant="danger" size="xs">
                  {props.host.ui.t('ui_showcase_button_danger')}
                </Button>
                <Badge variant="accent" size="xs">
                  {props.host.ui.t('ui_showcase_badge_accent')}
                </Badge>
                <Badge variant="success" size="xs">
                  {props.host.ui.t('ui_showcase_badge_success')}
                </Badge>
              </div>
              <Input
                value={sampleInput()}
                placeholder={props.host.ui.t('ui_showcase_input_placeholder')}
                aria-label={props.host.ui.t('ui_showcase_input_placeholder')}
                onInput={(
                  e: InputEvent & { currentTarget: HTMLInputElement }
                ) => setSampleInput(e.currentTarget.value)}
              />
              <div class="flex flex-wrap items-center gap-4">
                <ToggleSwitch
                  size="sm"
                  checked={sampleToggle()}
                  label={props.host.ui.t('ui_showcase_toggle')}
                  onChange={setSampleToggle}
                />
                <Checkbox
                  size="sm"
                  checked={sampleCheck()}
                  onChange={setSampleCheck}
                >
                  <Checkbox.Control />
                  <Checkbox.Label>
                    {props.host.ui.t('ui_showcase_checkbox')}
                  </Checkbox.Label>
                </Checkbox>
              </div>
              <Slider
                minValue={0}
                maxValue={100}
                step={1}
                value={[sampleSlider()]}
                onChange={(vals: number[]) => {
                  if (vals[0] !== undefined) setSampleSlider(vals[0]);
                }}
              >
                <div class="flex items-center justify-between text-xs text-ink-muted">
                  <Slider.Label>Contrast preview</Slider.Label>
                  <Slider.ValueLabel />
                </div>
                <Slider.Track>
                  <Slider.Fill />
                  <Slider.Thumb>
                    <Slider.Input />
                  </Slider.Thumb>
                </Slider.Track>
              </Slider>
            </Card.Body>
          </Card>
        </div>
      </Show>

      <Show when={activeTab() === 'tokens'}>
        <Card variant="outlined">
          <Card.Body class="overflow-x-auto py-2.5">
            <table data-section="token-sheet" class="w-full text-left text-xs">
              <caption class="sr-only">
                {props.host.ui.t('ui_token_sheet')}
              </caption>
              <thead>
                <tr class="border-b border-edge-muted text-ink-muted">
                  <th scope="col" class="py-1.5 pr-2">
                    {props.host.ui.t('ui_col_pair')}
                  </th>
                  <th scope="col" class="py-1.5 pr-2">
                    {props.host.ui.t('ui_col_ratio')}
                  </th>
                  <th scope="col" class="py-1.5 pr-2">
                    {props.host.ui.t('ui_col_required')}
                  </th>
                  <th scope="col" class="py-1.5">
                    {props.host.ui.t('ui_col_status')}
                  </th>
                </tr>
              </thead>
              <tbody>
                <For each={audit().results}>
                  {(row) => (
                    <tr
                      data-pair={row.pairId}
                      data-pass={String(row.pass)}
                      class="border-b border-edge-muted/60 last:border-b-0"
                    >
                      <td class="py-1.5 pr-2">
                        <div class="flex items-center gap-1.5">
                          <span
                            aria-hidden="true"
                            class="inline-block size-3 rounded border border-edge-muted"
                            style={{ background: row.foregroundValue }}
                          />
                          <span
                            aria-hidden="true"
                            class="inline-block size-3 rounded border border-edge-muted"
                            style={{ background: row.backgroundValue }}
                          />
                          <span class="font-mono text-ink">{row.pairId}</span>
                        </div>
                      </td>
                      <td class="py-1.5 pr-2 font-mono tabular-nums text-ink">
                        {row.ratio ?? '-'}
                      </td>
                      <td class="py-1.5 pr-2 font-mono tabular-nums text-ink-muted">
                        {row.required}:1
                      </td>
                      <td class="py-1.5">
                        <Badge
                          variant={row.pass ? 'success' : 'outline'}
                          size="xs"
                          class={
                            row.pass
                              ? undefined
                              : 'border-failure/40 bg-failure-bg text-failure'
                          }
                        >
                          {row.ratio === null
                            ? props.host.ui.t('error_color_unparsed')
                            : row.ratio >= 7.0
                              ? props.host.ui.t('ui_pass_aaa')
                              : row.pass
                                ? props.host.ui.t('ui_pass_aa')
                                : props.host.ui.t('ui_fail')}
                        </Badge>
                      </td>
                    </tr>
                  )}
                </For>
              </tbody>
            </table>
          </Card.Body>
        </Card>
      </Show>

      <Show when={activeTab() === 'editor'}>
        <Card variant="outlined" data-testid="theme-live-editor">
          <Card.Header class="py-2.5">
            <Card.Title>{props.host.ui.t('ui_tab_editor')}</Card.Title>
            <Card.Description>
              {props.host.ui.t('ui_live_editor_hint')}
            </Card.Description>
          </Card.Header>
          <Card.Body class="flex flex-col gap-3 py-2.5">
            <div class="flex flex-col gap-1">
              <span class="text-xs font-medium text-ink">
                {props.host.ui.t('ui_select_token_label')}
              </span>
              <Select<SelectOption<string>>
                options={tokenOptions()}
                optionValue="value"
                optionTextValue="label"
                value={tokenOptions().find((o) => o.value === selectedToken())}
                onChange={(opt: SelectOption<string> | null) => {
                  if (opt) setSelectedToken(opt.value);
                }}
                aria-label={props.host.ui.t('ui_select_token_label')}
              >
                <Select.Trigger>
                  <Select.Value<SelectOption<string>>>
                    {(state: {
                      selectedOption: () => SelectOption<string> | undefined;
                    }) => state.selectedOption()?.label ?? selectedToken()}
                  </Select.Value>
                  <Select.Icon />
                </Select.Trigger>
                <Select.Content portalScope="local">
                  <Select.Listbox />
                </Select.Content>
              </Select>
            </div>

            <ColorPicker.Root
              value={selectedHex()}
              onChange={onTokenColorChange}
              data-testid="theme-color-picker"
            >
              <div class="flex items-center gap-2">
                <ColorPicker.Preview />
                <ColorPicker.Input aria-label={selectedToken()} />
              </div>
              <ColorPicker.Field />
              <ColorPicker.HueTrack />
            </ColorPicker.Root>

            <div class="flex flex-wrap items-center gap-2">
              <Button
                variant="primary"
                size="xs"
                data-testid="theme-apply-preview-btn"
                disabled={Object.keys(overrides()).length === 0}
                onClick={onApplyPreviewNow}
              >
                {props.host.ui.t('ui_apply_preview')}
              </Button>
              <Button
                variant="secondary"
                size="xs"
                onClick={onResetToken}
                disabled={!(selectedToken() in overrides())}
              >
                {props.host.ui.t('ui_reset_token')}
              </Button>
              <Button
                variant="danger-ghost"
                size="xs"
                onClick={closePreview}
                disabled={
                  !previewActive() && Object.keys(overrides()).length === 0
                }
              >
                {props.host.ui.t('ui_reset_all')}
              </Button>
            </div>
          </Card.Body>
        </Card>
      </Show>
    </section>
  );
}

export function SettingsPage(props: ComponentProps) {
  const threshold = useHostSetting<string>(props.host, 'threshold', 'aa-45');
  const applyToApp = useHostSetting<boolean>(
    props.host,
    'apply-preview-to-app',
    false
  );
  const includeLarge = useHostSetting<boolean>(
    props.host,
    'include-large-text',
    true
  );

  const thresholdOptions = (): SelectOption<string>[] => [
    { value: 'aa-45', label: props.host.ui.t('setting_threshold_aa45') },
    { value: 'aaa-70', label: props.host.ui.t('setting_threshold_aaa70') },
  ];

  return (
    <section
      data-ext-settings="rox.theme-check"
      aria-label={props.host.ui.t('panel_settings')}
    >
      <Card variant="outlined">
        <Card.Header>
          <Card.Title>{props.host.ui.t('panel_settings')}</Card.Title>
          <Card.Description>
            {props.host.ui.t('help_overview')}
          </Card.Description>
        </Card.Header>
        <Card.Body class="flex flex-col gap-3">
          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink">
              {props.host.ui.t('setting_threshold_label')}
            </span>
            <Select<SelectOption<string>>
              options={thresholdOptions()}
              optionValue="value"
              optionTextValue="label"
              value={thresholdOptions().find(
                (o) => o.value === threshold.value()
              )}
              onChange={(opt: SelectOption<string> | null) => {
                if (opt) void threshold.set(opt.value);
              }}
              aria-label={props.host.ui.t('setting_threshold_label')}
            >
              <Select.Trigger>
                <Select.Value<SelectOption<string>>>
                  {(state: {
                    selectedOption: () => SelectOption<string> | undefined;
                  }) => state.selectedOption()?.label ?? threshold.value()}
                </Select.Value>
                <Select.Icon />
              </Select.Trigger>
              <Select.Content portalScope="local">
                <Select.Listbox />
              </Select.Content>
            </Select>
          </div>
          <ToggleSwitch
            size="md"
            checked={applyToApp.value()}
            label={props.host.ui.t('setting_apply-preview-to-app_label')}
            onChange={(checked: boolean) => void applyToApp.set(checked)}
          />
          <ToggleSwitch
            size="md"
            checked={includeLarge.value()}
            label={props.host.ui.t('setting_include-large-text_label')}
            onChange={(checked: boolean) => void includeLarge.set(checked)}
          />
        </Card.Body>
      </Card>
    </section>
  );
}
