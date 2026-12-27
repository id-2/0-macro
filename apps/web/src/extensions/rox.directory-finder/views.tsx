import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  EmptyStatePanel,
  Input,
  useHostSetting,
} from '@rox-one/extension-sdk/ui';
import { createSignal, For, type JSX, Show } from 'solid-js';
import {
  getRevealAttempts,
  isNativeFinderAvailable,
  revealPathSafely,
} from './model';

export function FinderPaneActionSlot(
  props: SlotProps<'pane-header-action'>
): JSX.Element {
  const preferParent = useHostSetting<boolean>(
    props.host,
    'prefer-parent-dir',
    true
  );
  const handleClick = async () => {
    const target = props.props.target;
    const candidate = target.title || target.id;
    const result = await revealPathSafely(candidate, {
      isFile: target.type === 'file',
      preferParentDir: preferParent.value(),
    });
    props.host.ui.toast(result.toastKey);
  };

  return (
    <Button
      size="sm"
      variant="ghost"
      aria-label={props.host.ui.t('slot_finder_pane_action')}
      data-testid="finder-pane-action-button"
      onClick={() => void handleClick()}
    >
      {props.host.ui.t('ui_reveal_button')}
    </Button>
  );
}

export function DirectoryFinderSettingsPage(
  props: ComponentProps
): JSX.Element {
  const copyFallback = useHostSetting<boolean>(
    props.host,
    'copy-path-fallback',
    true
  );
  const [pathInput, setPathInput] = createSignal('');
  const [lastNormalized, setLastNormalized] = createSignal<string | undefined>(
    undefined
  );
  const [errorKey, setErrorKey] = createSignal<string | undefined>(undefined);

  const bridgeAvailable = () => isNativeFinderAvailable();

  const handleValidateAndReveal = async () => {
    setErrorKey(undefined);
    setLastNormalized(undefined);
    const result = await revealPathSafely(pathInput());
    if (result.normalized) {
      setLastNormalized(result.normalized);
    }
    if (!result.ok) {
      setErrorKey(result.toastKey);
    }
    props.host.ui.toast(result.toastKey);
  };

  const handleCopyNormalized = async () => {
    const normalized = lastNormalized();
    if (!normalized) return;
    if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(normalized);
      props.host.ui.toast('ui_copied_toast');
    }
  };

  return (
    <Card
      variant="outlined"
      class="flex flex-col gap-3 p-4"
      data-testid="directory-finder-settings"
    >
      <div class="flex flex-wrap items-center justify-between gap-2 border-b border-edge-muted pb-2">
        <span class="text-sm font-semibold text-ink">
          {props.host.ui.t('panel_settings')}
        </span>
        <Badge
          size="xs"
          variant={bridgeAvailable() ? 'success' : 'outline'}
          class={
            bridgeAvailable()
              ? undefined
              : 'border-warning/40 bg-warning-bg text-warning-ink'
          }
          data-testid="finder-bridge-badge"
        >
          {bridgeAvailable()
            ? props.host.ui.t('ui_bridge_available')
            : props.host.ui.t('ui_bridge_unavailable')}
        </Badge>
      </div>

      <Show when={!bridgeAvailable()}>
        <Card
          variant="outlined"
          class="border-warning/40 bg-warning-bg p-2.5"
          role="status"
          data-testid="finder-unavailable-notice"
        >
          <span class="text-xs text-warning-ink">
            {props.host.ui.t('ui_bridge_unavailable_detail')}
          </span>
        </Card>
      </Show>

      <div class="flex flex-col gap-2">
        <span class="text-xs font-semibold text-ink">
          {props.host.ui.t('ui_validate_path_heading')}
        </span>
        <Input
          size="sm"
          value={pathInput()}
          placeholder={props.host.ui.t('ui_path_placeholder')}
          aria-label={props.host.ui.t('ui_validate_path_heading')}
          data-testid="finder-path-input"
          onInput={(event: InputEvent & { currentTarget: HTMLInputElement }) =>
            setPathInput(event.currentTarget.value)
          }
        />
        <div class="flex flex-wrap items-center gap-2">
          <Button
            size="sm"
            variant="primary"
            data-testid="finder-check-button"
            onClick={() => void handleValidateAndReveal()}
          >
            {props.host.ui.t('ui_check_path')}
          </Button>
          <Show when={lastNormalized() && copyFallback.value()}>
            <Button
              size="sm"
              variant="outline"
              data-testid="finder-copy-button"
              onClick={() => void handleCopyNormalized()}
            >
              {props.host.ui.t('ui_copy_path')}
            </Button>
          </Show>
        </div>

        <Show when={lastNormalized()}>
          {(normalized) => (
            <div
              class="flex flex-col gap-0.5 rounded border border-edge-muted bg-control px-2.5 py-1.5 text-xs"
              data-testid="finder-normalized-output"
            >
              <span class="text-ink-muted">
                {props.host.ui.t('ui_normalized_label')}
              </span>
              <span class="font-mono text-ink">{normalized()}</span>
            </div>
          )}
        </Show>

        <Show when={errorKey()}>
          {(key) => (
            <Card
              variant="outlined"
              class="border-failure/40 bg-failure-bg p-2.5"
              role="alert"
              data-testid="finder-error-banner"
            >
              <span class="text-xs text-failure-ink">
                {props.host.ui.t(key())}
              </span>
            </Card>
          )}
        </Show>
      </div>

      <div class="flex flex-col gap-1.5">
        <span class="text-xs font-semibold text-ink">
          {props.host.ui.t('ui_recent_heading')}
        </span>
        <For
          each={getRevealAttempts()}
          fallback={
            <EmptyStatePanel
              title={props.host.ui.t('ui_recent_empty')}
              data-testid="finder-attempts-empty"
            />
          }
        >
          {(attempt) => (
            <div
              class="flex items-center justify-between gap-2 rounded border border-edge-muted bg-control px-2 py-1 text-xs"
              data-testid="finder-attempt-row"
            >
              <span class="truncate font-mono text-ink">
                {attempt.normalizedPath ?? attempt.rawPath}
              </span>
              <Badge
                size="xs"
                variant={
                  attempt.outcome === 'dispatched' ? 'success' : 'outline'
                }
                class={
                  attempt.outcome === 'rejected'
                    ? 'border-failure/40 bg-failure-bg text-failure-ink'
                    : attempt.outcome === 'bridge_unavailable'
                      ? 'border-warning/40 bg-warning-bg text-warning-ink'
                      : undefined
                }
              >
                {attempt.outcome}
              </Badge>
            </div>
          )}
        </For>
      </div>
    </Card>
  );
}
