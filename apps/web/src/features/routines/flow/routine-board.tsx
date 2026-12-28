import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button } from '@ui';
import { createMemo, createSignal, onCleanup, onMount, Show } from 'solid-js';
import { stepsByNode } from '../core/flow-history';
import type { HistoryRecord } from '../core/history';
import { projectRoutine } from '../core/routine-flow';
import { createFlowBoard } from '../primitives/flow-board';
import type { RoutineFlowApi } from '../queries/routine-flow';
import { FlowTrialPanel } from './flow-trial-panel';
import { RoutineFlowCanvas } from './routine-flow-canvas';
import type { FlowCanvasLabels, FlowCanvasNode, FlowLayout } from './types';

export type RoutineBoardProps = {
  api: RoutineFlowApi;
  scheduleId: string;
  revision: number;
  // Deliberately exclude instructions, tools, code and output payloads from the scene.
  steps: readonly ({ kind: 'agent' } | { kind: 'code'; title: string })[];
  busy: boolean;
  enabled: boolean;
  invalid?: string | null;
  trialSupported: boolean;
  trialDisabled: boolean;
  history: readonly HistoryRecord[];
  chosen?: HistoryRecord;
  onCurrent: () => void;
  onHistory: () => void;
  onOrdering?: (saving: boolean) => void;
  onStep: (index: number) => void;
  onResult: (record: HistoryRecord) => void;
  refreshHistory: () => Promise<unknown>;
};

export default function RoutineBoard(props: RoutineBoardProps) {
  const labels = (): FlowCanvasLabels => ({
    board: t('routinesUi.flowBoard'),
    code: t('routinesUi.flowCode'),
    agent: t('routinesUi.flowAgent'),
    input: t('routinesUi.flowInput'),
    output: t('routinesUi.flowOutput'),
    zoomIn: t('routinesUi.flowZoomIn'),
    zoomOut: t('routinesUi.flowZoomOut'),
    fit: t('routinesUi.flowFit'),
    undo: t('routinesUi.flowUndo'),
    redo: t('routinesUi.flowRedo'),
    earlier: t('routinesUi.flowEarlier'),
    later: t('routinesUi.flowLater'),
    connectHint: t('routinesUi.flowConnectHint'),
    cancel: t('routinesUi.flowCancel'),
    invalid: t('routinesUi.flowInvalid'),
    readOnly: t('routinesUi.flowReadOnly'),
    empty: t('routinesUi.flowEmpty'),
    help: t('routinesUi.flowHelp'),
  });
  const [online, setOnline] = createSignal(navigator.onLine);
  const syncOnline = () => setOnline(navigator.onLine);
  onMount(() => {
    window.addEventListener('online', syncOnline);
    window.addEventListener('offline', syncOnline);
    onCleanup(() => {
      window.removeEventListener('online', syncOnline);
      window.removeEventListener('offline', syncOnline);
    });
  });
  const historical = () => Boolean(props.chosen);
  const revision = () => props.chosen?.revision ?? props.revision;
  const readOnly = () =>
    historical() || props.busy || !online() || !!props.invalid;
  const board = createFlowBoard(props.api, {
    id: () => props.scheduleId,
    revision,
    readOnly,
  });
  const [selected, setSelected] = createSignal<string>();
  const [preview, setPreview] = createSignal<{
    revision: number;
    kind: 'check' | 'simulation';
  }>();
  const [lastOrder, setLastOrder] = createSignal<{
    revision: number;
    scheduleId: string;
    before: string;
    after: string;
  }>();
  async function changeOrder(ids: readonly string[]) {
    if (props.enabled || locked()) return false;
    setPreview(undefined);
    const before = nodes()
      .map((n) => n.label)
      .join(' → ');
    const scheduleId = props.scheduleId;
    props.onOrdering?.(true);
    const saved = await board.reorder(ids).finally(() => {
      props.onOrdering?.(false);
    });
    if (saved && props.scheduleId === scheduleId && !historical()) {
      setLastOrder({
        scheduleId,
        revision: props.revision,
        before,
        after: nodes()
          .map((n) => n.label)
          .join(' → '),
      });
    }
    return saved;
  }
  const binding = () => board.board();
  const steps = createMemo(() => {
    const b = binding();
    if (!b || b.scheduleId !== props.scheduleId || b.revision !== revision())
      return;
    if (b.revision !== props.revision) {
      return b.stepKinds.map((kind, i) =>
        kind === 'code'
          ? { kind, title: `${t('routinesUi.flowCode')} ${i + 1}` }
          : { kind }
      );
    }
    if (
      b.nodeIds.length !== props.steps.length ||
      b.stepKinds.some((kind, i) => kind !== props.steps[i]?.kind)
    )
      return;
    return props.steps;
  });
  const record = () =>
    props.chosen ?? props.history.find((r) => r.revision === props.revision);
  const records = createMemo(() => {
    const b = binding();
    return b ? stepsByNode(b, props.scheduleId, record()) : undefined;
  });
  const nodes = createMemo<FlowCanvasNode[]>((previous) => {
    const b = binding(),
      list = steps();
    if (!b || !list) return board.saving() ? (previous ?? []) : [];
    const graph = projectRoutine(
      {
        scheduleId: props.scheduleId,
        revision: revision(),
        name: '',
        steps: list,
      },
      b,
      labels().agent
    );
    return graph.nodes.map((item, i) => {
      const kind = b.stepKinds[i] ?? 'agent';
      const result = records()?.get(item.id);
      const failed = result?.error !== undefined;
      const status =
        result?.kind === kind
          ? failed
            ? t('routinesUi.flowFailure')
            : t('routinesUi.flowOk')
          : undefined;
      return {
        id: item.id,
        label: item.label,
        kind,
        status,
        tone: status ? (failed ? 'error' : 'ok') : 'idle',
      };
    });
  });
  const layout = createMemo<FlowLayout>(() =>
    Object.fromEntries(
      (binding()?.positions ?? []).map(({ nodeId, x, y }) => [nodeId, { x, y }])
    )
  );
  const chosen = () => nodes().find((n) => n.id === selected()) ?? nodes()[0];
  const detail = () => {
    const node = chosen();
    const result = node && records()?.get(node.id);
    return result?.kind === node?.kind ? result : undefined;
  };
  const locked = () => readOnly() || board.failed() || !!board.conflict();
  const compare = (revision: number, layout: number) =>
    `${revision} · ${t('routinesUi.flowLayout')} ${layout}`;
  return (
    <div
      class="flex min-h-0 flex-1 flex-col gap-2 overflow-auto p-3 text-sm"
      data-testid="routine-board"
    >
      <div class="flex flex-wrap items-center gap-2">
        <span>
          {t('routinesUi.flowRev')} {revision()}
        </span>
        <Show when={binding()}>
          {(data) => (
            <span class="text-ink-muted">
              {t('routinesUi.flowLayout')} {data().layoutRevision} ·{' '}
              {board.saving()
                ? t('routinesUi.flowSaving')
                : board.failed()
                  ? t('routinesUi.flowReadOnly')
                  : t('routinesUi.flowSaved')}
            </span>
          )}
        </Show>
        <Show when={historical()}>
          <Button size="sm" variant="secondary" onClick={props.onCurrent}>
            {t('routinesUi.flowCurrent')}
          </Button>
        </Show>
        <Button
          size="sm"
          variant="ghost"
          disabled={board.saving()}
          onClick={props.onHistory}
        >
          {t('routinesUi.flowHistory')}
        </Button>
        <Button
          size="sm"
          variant="ghost"
          disabled={board.saving()}
          onClick={() => fireAndForget(board.refresh(), 'routines')}
        >
          {t('routinesUi.flowUpdate')}
        </Button>
        <Show when={nodes().length > 0 && !historical()}>
          <Button
            size="sm"
            variant="secondary"
            disabled={locked() || board.saving()}
            onClick={() =>
              fireAndForget(
                board.validate().then((ok) => {
                  if (ok) setPreview({ revision: revision(), kind: 'check' });
                }),
                'routines'
              )
            }
          >
            {t('routinesUi.flowCheck')}
          </Button>
          <Button
            size="sm"
            variant="secondary"
            disabled={locked() || board.saving()}
            onClick={() =>
              setPreview({ revision: revision(), kind: 'simulation' })
            }
          >
            {t('routinesUi.flowSimulation')}
          </Button>
        </Show>
      </div>
      <Show
        when={preview()?.revision === revision() && !historical() && !locked()}
      >
        <div role="status" class="text-xs text-ink-muted">
          {preview()?.kind === 'simulation'
            ? `${t('routinesUi.flowSimNote')} ${nodes()
                .map((n) => n.label)
                .join(' → ')}`
            : t('routinesUi.flowValid')}
        </div>
      </Show>
      <Show
        when={
          lastOrder()?.scheduleId === props.scheduleId &&
          lastOrder()?.revision === props.revision &&
          !historical() &&
          !locked() &&
          lastOrder()
        }
      >
        {(change) => (
          <details class="break-words text-xs">
            <summary>{t('routinesUi.flowOrder')}</summary>
            <del>{change().before}</del>
            <div>
              <ins>{change().after}</ins>
            </div>
          </details>
        )}
      </Show>
      <Show when={!online()}>
        <p role="alert">{t('routinesUi.flowOffline')}</p>
      </Show>
      <Show when={props.busy || props.invalid}>
        <p role="status">{props.invalid || t('routinesUi.flowUnsaved')}</p>
      </Show>
      <Show when={board.failed() || (!!binding() && !steps())}>
        <p role="alert" class="text-failure">
          {binding()
            ? t('routinesUi.flowSaveFail')
            : t('routinesUi.flowLoadFail')}
          <Show when={board.conflict()}>
            {(remote) => (
              <span>
                {' '}
                {t('routinesUi.flowConflict')} ·{' '}
                {compare(revision(), binding()?.layoutRevision ?? 0)} /{' '}
                {compare(remote().revision, remote().layoutRevision)}
              </span>
            )}
          </Show>
        </p>
      </Show>
      <Show when={!board.failed() && !binding()}>
        <p role="status">{t('routinesUi.flowLoading')}</p>
      </Show>
      <Show when={nodes().length > 0}>
        <div class="flex flex-wrap items-center gap-2 text-xs text-ink-muted">
          <Show when={revision() !== props.revision}>
            <span>{t('routinesUi.flowOld')}</span>
          </Show>
          <Show
            when={record()}
            fallback={<span>{t('routinesUi.flowNoRun')}</span>}
          >
            {(run) => (
              <>
                <span>
                  {t('routinesUi.flowEvent')} {run().id?.slice(0, 8)} ·{' '}
                  {run().startedAt}
                </span>
                <Show
                  when={
                    !records()?.size || records()?.size !== run().steps?.length
                  }
                >
                  <span>{t('routinesUi.flowPartial')}</span>
                </Show>
                <Show when={run().resource}>
                  <Button
                    size="sm"
                    variant="ghost"
                    onClick={() => props.onResult(run())}
                  >
                    {t('routinesUi.flowOpenResult')}
                  </Button>
                </Show>
              </>
            )}
          </Show>
        </div>
        <Show when={!historical() && props.enabled && nodes().length > 1}>
          <p class="text-xs text-ink-muted">{t('routinesUi.flowSnapshot')}</p>
        </Show>
        <div class="flex min-h-80 flex-1 flex-col">
          <RoutineFlowCanvas
            boardKey={
              props.scheduleId + (historical() ? `-run-${revision()}` : '')
            }
            labels={labels()}
            nodes={nodes()}
            layout={layout()}
            selectedId={chosen()?.id}
            onSelect={setSelected}
            readOnly={locked()}
            busy={board.saving()}
            orderLocked={props.enabled}
            onLayout={(next) => {
              setPreview(undefined);
              fireAndForget(
                board.position(next).then(() => undefined),
                'routines'
              );
            }}
            onReorder={changeOrder}
          />
        </div>
        <div
          class="flex flex-wrap items-center gap-2 rounded-lg border border-edge-muted p-2"
          data-testid="flow-inspector"
        >
          <Show
            when={chosen()}
            fallback={
              <span class="text-ink-muted">{t('routinesUi.flowPick')}</span>
            }
          >
            {(node) => (
              <>
                <strong>
                  {t('routinesUi.flowStep')}{' '}
                  {nodes().findIndex((n) => n.id === node().id) + 1} ·{' '}
                  {node().label}
                </strong>
                <span>{node().status}</span>
                <Show when={detail()}>
                  {(result) => {
                    const step = () => result();
                    return (
                      <>
                        <Show when={step().kind === 'code' && step()}>
                          {(value) => {
                            const calls = () => {
                              const item = value();
                              return item.kind === 'code' ? item : undefined;
                            };
                            return (
                              <span>
                                {t('routinesUi.flowCalls')}{' '}
                                {calls()?.calls.length}
                                {calls()?.callsTruncated ? '+' : ''}
                              </span>
                            );
                          }}
                        </Show>
                        <span class="break-words text-failure">
                          {step().error}
                        </span>
                      </>
                    );
                  }}
                </Show>
                <Show when={!historical()}>
                  <Button
                    size="sm"
                    variant="secondary"
                    disabled={board.saving()}
                    onClick={() =>
                      props.onStep(nodes().findIndex((n) => n.id === node().id))
                    }
                  >
                    {t('routinesUi.flowList')}
                  </Button>
                </Show>
              </>
            )}
          </Show>
        </div>
        <Show when={!historical()}>
          <Show
            when={props.trialSupported}
            fallback={
              <span class="text-xs text-ink-muted">
                {t('routinesUi.flowNotSupported')}
              </span>
            }
          >
            <FlowTrialPanel
              api={props.api}
              scheduleId={props.scheduleId}
              revision={props.revision}
              disabled={locked() || props.trialDisabled || board.saving()}
              refreshHistory={props.refreshHistory}
            />
          </Show>
        </Show>
      </Show>
    </div>
  );
}
