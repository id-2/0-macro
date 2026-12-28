import { LocalRuntimeSetup } from '@app/features/local-runtime/local-runtime-setup';
import { useBundledRuntime } from '@app/features/local-runtime/queries/bundled-runtime';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import LaptopIcon from '@icon/system/regular/laptop.svg';
import {
  type MacrodStatus as MacrodSnapshot,
  macrodInspect,
  macrodStart,
  macrodStatus,
  macrodStop,
  onMacrodStatus,
} from '@macro/tauri/macrod';
import { useAgentsQuery } from '@queries/agents/agents';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { Button, Spinner } from '@ui';
import {
  createSignal,
  Match,
  onCleanup,
  onMount,
  Show,
  Switch,
} from 'solid-js';
import { HarnessIcon, StatusDot } from '../integration-ui';
import { SettingsCard } from '../primitives';
import { MachineSection } from './connected-runtimes-section';

function errorMessage(error: unknown, fallback: string): string {
  if (typeof error === 'string' && error.length > 0) return error;
  if (error instanceof Error && error.message) return error.message;
  return fallback;
}

/**
 * The Machines page's "This computer" card on the desktop app: the bundled
 * macrod daemon, set up in one click. Renders nothing on the web or on a
 * desktop build without the daemon.
 */
export function LocalRuntimeCard() {
  const bundled = useBundledRuntime();
  const available = () => {
    const runtime = bundled();
    return runtime.kind === 'available' ? runtime : undefined;
  };
  return (
    <Show when={available()}>
      {(runtime) => (
        <div>
          <h2 class="mb-3 px-6 text-sm font-semibold text-ink">
            {t('localRuntime.thisComputer')}
          </h2>
          <SettingsCard inset="wide">
            <ThisComputerRuntime
              defaultWorkspace={runtime().defaultWorkspace}
            />
          </SettingsCard>
        </div>
      )}
    </Show>
  );
}

/**
 * One-click local runtime on the desktop app: the bundled macrod daemon is
 * configured, paired, and supervised without the user touching a terminal.
 * Setup runs through the shared `LocalRuntimeSetupPanel`, which also creates
 * an agent on the runtime; the app-wide `MacrodPairingApprover` asks before it
 * approves the daemon's pairing code, so no code is ever typed. A configured daemon that
 * is not running gets `Start`. Mount only where the bundled daemon is
 * available (`useBundledRuntime`).
 */
export function ThisComputerRuntime(props: {
  defaultWorkspace?: string;
  /**
   * Connect this computer without making an agent, for the agent editor,
   * which binds the agent it is editing; defaults to making one.
   */
  createsAgent?: boolean;
  /**
   * This computer's runtime once connect-only setup checked and connected
   * it; `undefined` once it stops running.
   */
  onConnected?: (harnessId: string | undefined) => void;
}) {
  const createsAgent = () => props.createsAgent ?? true;
  const agentsQuery = useAgentsQuery();
  const [snapshot, setSnapshot] = createSignal<MacrodSnapshot>();
  /** Whether a config already exists on disk (daemon may be stopped). */
  const [configured, setConfigured] = createSignal(false);
  /** The setup panel, and the running daemon it finishes when set. */
  const [setup, setSetup] = createSignal<{ running?: MacrodSnapshot }>();
  const [busy, setBusy] = createSignal(false);

  const handleStatus = (next: MacrodSnapshot) => {
    setSnapshot(next);
    if (next.phase === 'running') setConfigured(true);
    // A runtime counts as connected only once setup checked the account can
    // use it (the panel's connected state); one that stops no longer does.
    else props.onConnected?.(undefined);
  };

  onMount(() => {
    let disposed = false;
    let unlisten: UnlistenFn | undefined;
    const probe = async () => {
      try {
        const current = await macrodStatus();
        if (disposed) return;
        handleStatus(current);
        unlisten = await onMacrodStatus(handleStatus);
        if (disposed) {
          fireAndForget(unlisten(), 'local-runtime-card');
          return;
        }
        const inspection = await macrodInspect();
        if (!disposed && inspection.exists) setConfigured(true);
      } catch (error) {
        console.error('could not probe the bundled macrod daemon', error);
      }
    };
    fireAndForget(probe(), 'local-runtime-card');
    onCleanup(() => {
      disposed = true;
      const dispose = unlisten;
      if (dispose) fireAndForget(dispose(), 'local-runtime-card');
    });
  });

  /** The agent bound to the running daemon, once the agents list answers. */
  const boundAgent = () => {
    const harnessId = snapshot()?.harnessId;
    if (!harnessId || !agentsQuery.isSuccess) return undefined;
    return agentsQuery.data.find((agent) => agent.harness_id === harnessId);
  };

  const startExisting = async () => {
    if (busy()) return;
    setBusy(true);
    try {
      await macrodStart({});
    } catch (error) {
      toast.failure(errorMessage(error, t('localRuntime.startFailed')));
    } finally {
      setBusy(false);
    }
  };

  const stop = async () => {
    if (busy()) return;
    setBusy(true);
    try {
      await macrodStop();
    } catch (error) {
      toast.failure(errorMessage(error, t('localRuntime.stopFailed')));
    } finally {
      setBusy(false);
    }
  };

  const phase = () => snapshot()?.phase ?? 'stopped';
  const working = () =>
    phase() === 'starting' ||
    phase() === 'installing-adapter' ||
    phase() === 'pairing';

  return (
    <MachineSection>
      <HarnessIcon>
        <LaptopIcon />
      </HarnessIcon>
      <div class="min-w-0 flex-1">
        <div class="flex min-h-5 items-center justify-between gap-3">
          <div class="flex min-w-0 items-center gap-2">
            <h2 class="min-w-0 text-sm/5 font-medium text-ink">
              {t('localRuntime.title')}
            </h2>
            <StatusDot
              state={
                phase() === 'running'
                  ? 'connected'
                  : phase() === 'error'
                    ? 'attention'
                    : 'disconnected'
              }
              label={
                phase() === 'running'
                  ? t('localRuntime.statusRunning')
                  : phase() === 'error'
                    ? t('localRuntime.statusError')
                    : t('localRuntime.statusStopped')
              }
            />
          </div>
          <Show when={phase() === 'running' && !setup()}>
            <Button
              type="button"
              variant="secondary"
              size="sm"
              disabled={busy()}
              onClick={() => fireAndForget(stop(), 'local-runtime-card')}
            >
              {t('localRuntime.stop')}
            </Button>
          </Show>
        </div>
        <p class="mt-1 text-sm text-ink-muted">
          {t('localRuntime.cardDescription')}
        </p>

        <Switch>
          <Match when={setup()}>
            {(open) => (
              <div class="mt-4">
                <LocalRuntimeSetup
                  defaultWorkspace={props.defaultWorkspace}
                  running={open().running}
                  onClose={() => setSetup(undefined)}
                  createsAgent={createsAgent()}
                  onConnected={props.onConnected}
                />
              </div>
            )}
          </Match>

          <Match when={working()}>
            <div class="mt-4 flex items-center gap-2 text-sm text-ink-muted">
              <Spinner size="sm" decorative />
              <Switch>
                <Match when={phase() === 'installing-adapter'}>
                  {t('localRuntime.stepConnectInstalling', {
                    agent: snapshot()?.agentName ?? '',
                  })}
                </Match>
                <Match when={phase() === 'pairing'}>
                  {t('localRuntime.stepConnectPairing')}
                </Match>
                <Match when>{t('localRuntime.starting')}</Match>
              </Switch>
            </div>
          </Match>

          {/* Connect-only: finish an already running daemon through setup, so
              the account check runs before its runtime is handed back. */}
          <Match
            when={
              !createsAgent() && phase() === 'running'
                ? snapshot()?.harnessId
                : undefined
            }
          >
            {(_harnessId) => (
              <div class="mt-4">
                <LocalRuntimeSetup
                  defaultWorkspace={props.defaultWorkspace}
                  running={snapshot()}
                  createsAgent={false}
                  onConnected={props.onConnected}
                />
              </div>
            )}
          </Match>

          <Match when={phase() === 'running'}>
            <Show
              when={boundAgent()}
              fallback={
                <div class="mt-4 flex flex-wrap items-center gap-3">
                  <p class="text-sm text-ink-muted">
                    {t('localRuntime.noRoxAgent', {
                      agent:
                        snapshot()?.agentName ?? t('localRuntime.yourAgent'),
                    })}
                  </p>
                  <Button
                    type="button"
                    variant="primary"
                    size="sm"
                    onClick={() => setSetup({ running: snapshot() })}
                  >
                    {t('localRuntime.createAgent')}
                  </Button>
                </div>
              }
            >
              {(agent) => (
                <div class="mt-4 flex flex-col gap-1 text-sm text-ink-muted">
                  <p>
                    {t('localRuntime.agentReady', {
                      handle: agent().bot.handle,
                    })}
                  </p>
                  <Show when={snapshot()?.workspace}>
                    {(dir) => (
                      <p>
                        {t('localRuntime.readyWorkspace', { workspace: dir() })}
                      </p>
                    )}
                  </Show>
                </div>
              )}
            </Show>
          </Match>

          <Match when={phase() === 'error'}>
            <div class="mt-4 flex flex-wrap items-center gap-3">
              <p class="text-sm text-failure">
                {snapshot()?.lastError ?? t('localRuntime.stopped')}
              </p>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                disabled={busy()}
                onClick={() =>
                  configured()
                    ? fireAndForget(startExisting(), 'local-runtime-card')
                    : setSetup({})
                }
              >
                {t('localRuntime.tryAgain')}
              </Button>
            </div>
          </Match>

          <Match when={configured()}>
            <div class="mt-4 flex flex-wrap items-center gap-3">
              <p class="text-sm text-ink-muted">
                {t('localRuntime.setUpNotRunning')}
              </p>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                disabled={busy()}
                onClick={() =>
                  fireAndForget(startExisting(), 'local-runtime-card')
                }
              >
                {busy() ? t('localRuntime.starting') : t('localRuntime.start')}
              </Button>
            </div>
          </Match>

          <Match when>
            <div class="mt-4">
              <Button
                type="button"
                variant="primary"
                size="sm"
                onClick={() => setSetup({})}
              >
                {t('localRuntime.setUp')}
              </Button>
            </div>
          </Match>
        </Switch>
      </div>
    </MachineSection>
  );
}
