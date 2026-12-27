import type { AgentSession } from '@core/agent-session/AgentSession';
import { assertConcreteModel } from '@core/component/AI/constant/model-channels';
import { fireAndForget } from '@core/util/fireAndForget';
import {
  type EffortSelection,
  effortConfigOption,
} from '../state/session-config';
import { confirmSessionControl } from './confirm-session-control';

/**
 * Resolve once the runtime has reported its configuration. A new session's
 * fold may be loaded before the `session/new` reply lands, with nothing yet to
 * compare a model or effort against.
 */
export function sessionConfigReported(
  session: Pick<AgentSession, 'snapshot' | 'subscribe'>
): Promise<void> {
  return new Promise<void>((resolve, reject) => {
    let finished = false;
    const finish = (error?: Error) => {
      if (finished) return;
      finished = true;
      clearTimeout(timeout);
      unsubscribe();
      if (error) reject(error);
      else resolve();
    };
    const inspect = async () => {
      try {
        const snapshot = await session.snapshot();
        if (snapshot.metadata.configOptions.length > 0) finish();
      } catch (error) {
        finish(
          error instanceof Error
            ? error
            : new Error('Could not read the session configuration.')
        );
      }
    };
    const timeout = setTimeout(
      () => finish(new Error('The agent did not report its configuration.')),
      60_000
    );
    const unsubscribe = session.subscribe(() =>
      fireAndForget(inspect(), 'agent-session')
    );
    fireAndForget(inspect(), 'agent-session');
  });
}

/**
 * Confirm the selected model, then validate a setting that rides it (effort,
 * speed, or where the conversation is processed) against its runtime
 * snapshot.
 */
export async function configureSessionModel(
  session: Pick<
    AgentSession,
    'id' | 'issue' | 'snapshot' | 'subscribe' | 'refresh' | 'retract'
  >,
  model: string | undefined,
  effort?: EffortSelection
) {
  assertConcreteModel(model);
  if (model && (await session.snapshot()).metadata.model !== model) {
    await confirmSessionControl(session, { type: 'setModel', model });
    if ((await session.snapshot()).metadata.model !== model) {
      throw new Error(
        'The agent did not confirm the selected model. Select a model and try again.'
      );
    }
  }
  if (!effort) return;
  const options = (await session.snapshot()).metadata.configOptions;
  const thoughtLevel = effortConfigOption(options);
  const candidate = options.find((option) => option.id === effort.configId);
  const option =
    thoughtLevel?.id === effort.configId
      ? thoughtLevel
      : candidate?.type === 'select'
        ? candidate
        : undefined;
  if (
    option?.id !== effort.configId ||
    !option.options.some((choice) => choice.value === effort.value)
  ) {
    const setting =
      effort.configId === 'speed' || effort.configId === 'processing'
        ? effort.configId
        : 'effort';
    throw new Error(`The selected model no longer supports this ${setting}.`);
  }
  if (option.currentValue === effort.value) return;
  await confirmSessionControl(session, {
    type: 'setConfigOption',
    configId: effort.configId,
    value: effort.value,
  });
}
