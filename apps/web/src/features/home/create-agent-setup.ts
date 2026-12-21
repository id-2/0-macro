import { useUserId } from '@core/context/user';
import { useSearchParams } from '@solidjs/router';
import {
  type Accessor,
  createEffect,
  createSignal,
  on,
  onCleanup,
} from 'solid-js';
import { agentSetupApi, SetupRequestError } from './agent-setup-api';
import { setupCopy } from './agent-setup-copy';
import {
  pollAgentSetup,
  type SetupCapability,
  type SetupClient,
  type SetupStatus,
} from './agent-setup';

type SetupSelection = { client?: SetupClient; capability?: SetupCapability };
export type AgentSetup = {
  status: Accessor<SetupStatus | undefined>;
  open: Accessor<boolean>;
  show: (open: boolean) => void;
  readError: Accessor<boolean>;
  actionError: Accessor<string>;
  busy: Accessor<boolean>;
  retry: () => void;
  start: (selection: SetupSelection) => Promise<void>;
  rollback: (runId: string) => Promise<void>;
};

export function createAgentSetup(): AgentSetup {
  const userId = useUserId();
  const [query, setQuery] = useSearchParams<{ agentSetup?: string }>();
  const [status, setStatus] = createSignal<SetupStatus>();
  const [readError, setReadError] = createSignal(false);
  const [actionError, setActionError] = createSignal('');
  const [busy, setBusy] = createSignal(false);
  const [refresh, setRefresh] = createSignal(0);
  const open = () => query.agentSetup === '1';
  const show = (value: boolean) => {
    setActionError('');
    setQuery(
      { agentSetup: value ? '1' : undefined },
      { replace: true, scroll: false }
    );
  };
  const retry = () => setRefresh((value) => value + 1);
  let action: AbortController | undefined;

  createEffect(
    on(userId, () => {
      onCleanup(() => action?.abort());
      setBusy(false);
      setStatus(undefined);
      setReadError(false);
      setActionError('');
    })
  );

  createEffect(() => {
    if (!userId() || busy()) return;
    refresh();
    const live = open();
    onCleanup(
      pollAgentSetup(
        agentSetupApi.status,
        (value) => {
          setStatus(value);
          setReadError(false);
          const run = value.run;
          if (run?.state === 'rolled_back' || run?.state === 'complete')
            return false;
          // Only the sidebar status follows an active run after closing the
          // window, so the card disappears when the agent finishes.
          return live || (run?.state === 'active' && run.nextStep !== null);
        },
        () => {
          setReadError(true);
          const run = status()?.run;
          return live || (run?.state === 'active' && run.nextStep !== null);
        }
      )
    );
  });

  async function mutate(
    send: (signal: AbortSignal) => Promise<SetupStatus>,
    failure: () => string
  ) {
    if (busy() || !userId()) return;
    const controller = new AbortController();
    action = controller;
    setBusy(true);
    setActionError('');
    try {
      const value = await send(controller.signal);
      if (!controller.signal.aborted) {
        setStatus(value);
        setReadError(false);
      }
    } catch (error) {
      if (!controller.signal.aborted) {
        setActionError(
          error instanceof SetupRequestError && error.status === 429
            ? setupCopy().tooMany
            : failure()
        );
      }
    } finally {
      if (action === controller) action = undefined;
      if (!controller.signal.aborted) setBusy(false);
    }
  }

  return {
    status,
    open,
    show,
    readError,
    actionError,
    busy,
    retry,
    start: (selection) =>
      mutate(
        (signal) => agentSetupApi.start(selection, signal),
        () => setupCopy().writeFailed
      ),
    rollback: (runId) =>
      mutate(
        (signal) => agentSetupApi.rollback(runId, signal),
        () => setupCopy().undoFailed
      ),
  };
}
