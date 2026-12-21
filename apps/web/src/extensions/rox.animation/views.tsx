// SolidJS UI contributions for `rox.animation`.
import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  EmptyStatePanel,
  Panel,
  Slider,
  Surface,
  TextField,
} from '@rox-one/extension-sdk/ui';
import {
  createEffect,
  createMemo,
  createSignal,
  For,
  type JSX,
  onCleanup,
  Show,
} from 'solid-js';
import {
  clampSceneHeight,
  DEFAULT_SCENE_DOCUMENT,
  DEFAULT_SCENE_JSON,
  exportSceneHtml,
  type SceneDocument,
  type SceneTone,
  validateSceneJson,
  validateScenePath,
} from './model';

function nodeFillClass(tone: SceneTone, active: boolean): string {
  if (active) {
    if (tone === 'success') return 'fill-success-bg';
    if (tone === 'warning') return 'fill-warning-bg';
    if (tone === 'danger') return 'fill-failure-bg';
    return 'fill-accent-bg';
  }
  return 'fill-surface';
}

function nodeStrokeClass(tone: SceneTone, active: boolean): string {
  if (active) {
    if (tone === 'success') return 'stroke-success';
    if (tone === 'warning') return 'stroke-warning';
    if (tone === 'danger') return 'stroke-failure';
    return 'stroke-accent';
  }
  return 'stroke-edge';
}

interface ScenePlayerProps {
  readonly scene: SceneDocument;
  readonly stepDurationMs: number;
  readonly translate: (
    key: string,
    values?: Record<string, string | number>
  ) => string;
}

function ScenePlayer(props: ScenePlayerProps): JSX.Element {
  const [stepIndex, setStepIndex] = createSignal(0);
  const [playing, setPlaying] = createSignal(false);

  const clampedIndex = createMemo(() => {
    const maxIdx = Math.max(0, props.scene.steps.length - 1);
    return Math.min(Math.max(0, stepIndex()), maxIdx);
  });

  const activeStep = createMemo(() => props.scene.steps[clampedIndex()]);

  const nodeMap = createMemo(() => {
    const map = new Map<string, (typeof props.scene.nodes)[number]>();
    for (const node of props.scene.nodes) {
      map.set(node.id, node);
    }
    return map;
  });

  createEffect(() => {
    if (!playing() || props.scene.steps.length <= 1) return;
    const duration = Math.max(500, Math.min(10000, props.stepDurationMs));
    const timer = setInterval(() => {
      setStepIndex((curr) => (curr + 1) % props.scene.steps.length);
    }, duration);
    onCleanup(() => clearInterval(timer));
  });

  return (
    <div class="flex flex-col gap-2.5" data-testid="animation-player">
      <Surface class="overflow-hidden rounded-lg border border-edge bg-panel p-2">
        <svg
          viewBox={`0 0 ${props.scene.width} ${props.scene.height}`}
          role="img"
          aria-label={props.scene.title}
          class="h-auto w-full"
          data-testid="animation-svg"
        >
          <For each={props.scene.edges}>
            {(edge) => {
              const source = () => nodeMap().get(edge.from);
              const target = () => nodeMap().get(edge.to);
              const active = () =>
                activeStep()?.activeEdgeIds.includes(edge.id) ?? false;
              return (
                <Show when={source() && target()}>
                  <g>
                    <line
                      x1={source()!.x + source()!.width / 2}
                      y1={source()!.y + source()!.height / 2}
                      x2={target()!.x + target()!.width / 2}
                      y2={target()!.y + target()!.height / 2}
                      class={active() ? 'stroke-accent' : 'stroke-edge'}
                      stroke-width={active() ? 3 : 1.5}
                    />
                    <Show when={edge.label}>
                      {(label) => (
                        <text
                          x={
                            (source()!.x +
                              source()!.width / 2 +
                              target()!.x +
                              target()!.width / 2) /
                            2
                          }
                          y={
                            (source()!.y +
                              source()!.height / 2 +
                              target()!.y +
                              target()!.height / 2) /
                              2 -
                            6
                          }
                          text-anchor="middle"
                          font-size="11"
                          class="fill-ink-muted"
                        >
                          {label()}
                        </text>
                      )}
                    </Show>
                  </g>
                </Show>
              );
            }}
          </For>
          <For each={props.scene.nodes}>
            {(node) => {
              const active = () =>
                activeStep()?.activeNodeIds.includes(node.id) ?? false;
              return (
                <g data-node-id={node.id}>
                  <rect
                    x={node.x}
                    y={node.y}
                    width={node.width}
                    height={node.height}
                    rx="8"
                    class={`${nodeFillClass(node.tone, active())} ${nodeStrokeClass(node.tone, active())}`}
                    stroke-width={active() ? 2.5 : 1}
                  />
                  <text
                    x={node.x + node.width / 2}
                    y={node.y + node.height / 2 + 4}
                    text-anchor="middle"
                    font-size="12"
                    class="fill-ink"
                  >
                    {node.label}
                  </text>
                </g>
              );
            }}
          </For>
        </svg>
      </Surface>

      <Show
        when={activeStep()}
        fallback={
          <EmptyStatePanel
            centered
            title={props.translate('ui_empty_steps')}
            class="py-3"
          />
        }
      >
        {(step) => (
          <Card variant="outlined" data-testid="animation-step-card">
            <Card.Body class="flex flex-col gap-1 text-xs">
              <div class="flex items-center justify-between gap-2">
                <span class="font-medium text-ink">{step().title}</span>
                <Badge size="xs" variant="accent" data-testid="animation-step">
                  {props.translate('ui_step_label', {
                    current: clampedIndex() + 1,
                    total: props.scene.steps.length,
                  })}
                </Badge>
              </div>
              <p class="text-ink-muted">{step().caption}</p>
            </Card.Body>
          </Card>
        )}
      </Show>

      <div class="flex items-center gap-2">
        <Button
          size="xs"
          variant="outline"
          disabled={clampedIndex() === 0}
          onClick={() => {
            setPlaying(false);
            setStepIndex((curr) => Math.max(0, curr - 1));
          }}
          data-testid="animation-btn-prev"
        >
          {props.translate('ui_action_prev')}
        </Button>
        <Button
          size="xs"
          variant="primary"
          disabled={props.scene.steps.length <= 1}
          onClick={() => setPlaying((prev) => !prev)}
          data-testid="animation-btn-play"
        >
          {playing()
            ? props.translate('ui_action_pause')
            : props.translate('ui_action_play')}
        </Button>
        <Button
          size="xs"
          variant="outline"
          disabled={clampedIndex() >= props.scene.steps.length - 1}
          onClick={() => {
            setPlaying(false);
            setStepIndex((curr) =>
              Math.min(props.scene.steps.length - 1, curr + 1)
            );
          }}
          data-testid="animation-btn-next"
        >
          {props.translate('ui_action_next')}
        </Button>
      </div>

      <Show when={props.scene.steps.length > 1}>
        <Slider
          minValue={1}
          maxValue={props.scene.steps.length}
          step={1}
          value={[clampedIndex() + 1]}
          aria-label={props.translate('ui_scrubber_label')}
          onChange={(values: number[]) => {
            const next = values[0];
            if (typeof next === 'number' && Number.isFinite(next)) {
              setPlaying(false);
              setStepIndex(
                Math.max(0, Math.min(props.scene.steps.length - 1, next - 1))
              );
            }
          }}
          data-testid="animation-scrubber"
        >
          <Slider.Track>
            <Slider.Fill />
            <Slider.Thumb>
              <Slider.Input />
            </Slider.Thumb>
          </Slider.Track>
        </Slider>
      </Show>
    </div>
  );
}

export function SceneDirectiveView(
  props: SlotProps<'message-directive'>
): JSX.Element {
  const safeFile = createMemo(() => validateScenePath(props.props.attrs.file));
  const safeHeight = createMemo(() =>
    clampSceneHeight(props.props.attrs.height)
  );
  const stepDurationMs = () =>
    Number(props.host.settings.get('step-duration-ms') ?? 2000);

  return (
    <Card
      variant="filled"
      class="border border-edge"
      data-testid="scene-directive-card"
    >
      <Card.Header class="flex flex-row items-center justify-between gap-2 border-b border-edge-muted">
        <span class="truncate text-xs font-medium text-ink">
          {safeFile() ?? props.host.ui.t('ui_directive_blocked')}
        </span>
        <Badge
          size="xs"
          variant={safeFile() ? 'accent' : 'outline'}
          class={
            safeFile()
              ? undefined
              : 'border-failure/40 bg-failure-bg text-failure-ink'
          }
        >
          {safeFile()
            ? props.host.ui.t('ui_valid_badge')
            : props.host.ui.t('ui_invalid_badge')}
        </Badge>
      </Card.Header>
      <Card.Body class="flex flex-col gap-2 text-xs">
        <Show
          when={safeFile()}
          fallback={
            <p
              role="alert"
              class="rounded-md border border-failure/40 bg-failure-bg px-2.5 py-1.5 text-failure-ink"
              data-testid="scene-directive-error"
            >
              {props.host.ui.t('ui_directive_blocked')}
            </p>
          }
        >
          {(file) => (
            <>
              <div class="flex items-center justify-between text-ink-muted">
                <span>
                  {props.host.ui.t('ui_directive_file', { file: file() })}
                </span>
                <span>
                  {props.host.ui.t('ui_directive_height', {
                    height: safeHeight(),
                  })}
                </span>
              </div>
              <ScenePlayer
                scene={DEFAULT_SCENE_DOCUMENT}
                stepDurationMs={stepDurationMs()}
                translate={(key, values) => props.host.ui.t(key, values)}
              />
            </>
          )}
        </Show>
      </Card.Body>
      <Card.Footer class="flex justify-end">
        <Button
          size="xs"
          variant="outline"
          onClick={() => {
            void props.host.ui.open('animation-studio');
          }}
        >
          {props.host.ui.t('ui_directive_open_studio')}
        </Button>
      </Card.Footer>
    </Card>
  );
}

export function AnimationStudioPanel(props: ComponentProps): JSX.Element {
  const [sourceJson, setSourceJson] = createSignal(DEFAULT_SCENE_JSON);
  const [exportedHtml, setExportedHtml] = createSignal<string | undefined>(
    undefined
  );
  const [exportError, setExportError] = createSignal<string | undefined>(
    undefined
  );

  const stepDurationMs = () =>
    Number(props.host.settings.get('step-duration-ms') ?? 2000);

  const validation = createMemo(() => validateSceneJson(sourceJson()));

  const handleExport = () => {
    const result = validation();
    if (!result.ok) {
      setExportError(props.host.ui.t('ui_error_export_blocked'));
      setExportedHtml(undefined);
      return;
    }
    setExportError(undefined);
    const html = exportSceneHtml(result.scene);
    setExportedHtml(html);
    props.host.ui.toast('ui_notice_exported');
  };

  return (
    <Panel class="min-h-0 flex-1" data-testid="animation-studio-panel">
      <Panel.Header class="justify-between gap-2">
        <span class="text-sm font-medium text-ink">
          {props.host.ui.t('panel_title')}
        </span>
        <Badge
          size="xs"
          variant={validation().ok ? 'success' : 'outline'}
          class={
            validation().ok
              ? undefined
              : 'border-failure/40 bg-failure-bg text-failure-ink'
          }
          data-testid="animation-validation-badge"
        >
          {validation().ok
            ? props.host.ui.t('ui_valid_badge')
            : props.host.ui.t('ui_invalid_badge')}
        </Badge>
      </Panel.Header>

      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <Show
          when={validation().ok ? validation() : null}
          fallback={
            <Card variant="outlined" data-testid="animation-errors">
              <Card.Body class="flex flex-col gap-1 text-xs text-failure-ink">
                <For
                  each={
                    validation().ok
                      ? []
                      : (
                          validation() as {
                            ok: false;
                            errors: readonly {
                              path: string;
                              message: string;
                            }[];
                          }
                        ).errors
                  }
                >
                  {(err) => (
                    <div class="rounded border border-failure/40 bg-failure-bg px-2 py-1">
                      {err.path}: {err.message}
                    </div>
                  )}
                </For>
              </Card.Body>
            </Card>
          }
        >
          {(valid) => {
            const v = valid();
            return (
              <>
                <div class="text-xs text-ink-muted">
                  {props.host.ui.t('ui_stats', {
                    nodes: v.ok ? v.scene.nodes.length : 0,
                    edges: v.ok ? v.scene.edges.length : 0,
                    steps: v.ok ? v.scene.steps.length : 0,
                  })}
                </div>
                <Show when={v.ok}>
                  <ScenePlayer
                    scene={
                      (
                        v as {
                          ok: true;
                          scene: SceneDocument;
                        }
                      ).scene
                    }
                    stepDurationMs={stepDurationMs()}
                    translate={(key, values) => props.host.ui.t(key, values)}
                  />
                </Show>
              </>
            );
          }}
        </Show>

        <TextField
          value={sourceJson()}
          onChange={(value: string) => setSourceJson(value)}
        >
          <TextField.Label>
            {props.host.ui.t('ui_editor_label')}
          </TextField.Label>
          <TextField.TextArea
            rows={8}
            aria-label={props.host.ui.t('ui_editor_label')}
            data-testid="animation-json-editor"
          />
        </TextField>

        <Show when={exportError()}>
          {(msg) => (
            <p
              role="alert"
              class="rounded-md border border-failure/40 bg-failure-bg px-2.5 py-1.5 text-xs text-failure-ink"
            >
              {msg()}
            </p>
          )}
        </Show>

        <div class="flex items-center justify-between gap-2">
          <Show when={exportedHtml()}>
            {(html) => (
              <span
                class="text-xs text-ink-muted"
                data-testid="animation-export-status"
              >
                {props.host.ui.t('ui_exported_label', { bytes: html().length })}
              </span>
            )}
          </Show>
          <Button
            size="sm"
            variant="primary"
            onClick={handleExport}
            data-testid="animation-btn-export"
          >
            {props.host.ui.t('ui_action_export')}
          </Button>
        </div>
      </Panel.Body>
    </Panel>
  );
}
