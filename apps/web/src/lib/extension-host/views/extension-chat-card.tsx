import {
  type ChoiceAnswer,
  ChoiceAnswerContext,
  createChoiceAnswerPath,
} from '@app/features/dynamic-ui/choice-answer';
import { Compose } from '@app/features/dynamic-ui/render';
import type { View } from '@app/features/dynamic-ui/view';
import { Md } from '@app/features/dynamic-ui/widgets/Md';
import { t } from '@app/lib/i18n';
import { createSignal, type JSX, Match, Show, Switch } from 'solid-js';
import { ExtensionBoundary } from '../components/extension-boundary';
import { useOptionalExtensionHost } from '../context/extension-host-context';
import type { ChatCardProps } from '../core/types';
import type { ExtensionHost } from '../primitives/host';
import { RenderedContribution } from './rendered-contribution';
import { TaskRunStatus } from './task-run-status';

/** What a tool call part gives the hook. */
export type ExtensionChatCardInput = {
  /** The tool call id; the card's `callId`. */
  callId: string;
  /** The enclosing session id, required for interactive `submit` answers. */
  sessionId?: string;
  /** The enclosing turn number, used for deterministic answer action ids. */
  turn?: number;
  input: unknown;
  output: unknown;
  error?: string | null;
  running: boolean;
};

type ViewCardData = { cardId: string; view: View; markdown: string };

function viewCardData(output: unknown): ViewCardData | undefined {
  if (typeof output !== 'object' || output === null) return undefined;
  const candidate =
    'data' in output &&
    typeof (output as { data: unknown }).data === 'object' &&
    (output as { data: unknown }).data !== null
      ? (output as { data: Record<string, unknown> }).data
      : (output as Record<string, unknown>);
  const { cardId, view, markdown } = candidate;
  return typeof cardId === 'string' &&
    typeof markdown === 'string' &&
    typeof view === 'object' &&
    view !== null
    ? { cardId, view: view as View, markdown }
    : undefined;
}

function ExtensionViewCardBody(props: {
  host: ExtensionHost;
  packageId: string;
  contributionKey: string;
  hasAnswerSchema: boolean;
  sessionId?: string;
  turn: number;
  card: ViewCardData;
  fallback: JSX.Element;
}): JSX.Element {
  const [textShown, setTextShown] = createSignal(false);
  const path = () =>
    props.hasAnswerSchema && props.sessionId !== undefined
      ? createChoiceAnswerPath((answer: ChoiceAnswer) =>
          props.host.submitCardAnswer(props.contributionKey, {
            sessionId: props.sessionId!,
            turn: props.turn,
            cardId: props.card.cardId,
            value: answer,
          })
        )
      : undefined;

  return (
    <ExtensionBoundary
      name={props.packageId}
      failedLabel={t('extensionHost.failed')}
      onError={(error) =>
        props.host.reportRenderError(props.contributionKey, error)
      }
      fallback={props.fallback}
    >
      <div
        class="flex flex-col gap-2"
        data-extension-view-card={props.card.cardId}
      >
        <ChoiceAnswerContext.Provider value={path()}>
          <Compose view={props.card.view} />
        </ChoiceAnswerContext.Provider>
        <button
          type="button"
          class="self-start text-xs text-ink-muted underline"
          onClick={() => setTextShown(!textShown())}
        >
          {textShown()
            ? t('extensionHost.textVersionHide')
            : t('extensionHost.textVersionShow')}
        </button>
        <Show when={textShown()}>
          <Md markdown={props.card.markdown} />
        </Show>
      </div>
    </ExtensionBoundary>
  );
}

/**
 * Host hook for `chatCard` contributions — supports both `render: component`
 * (package Solid component receiving SDK `ChatCardProps`) and `render: view`
 * (server-decoded `dynamic_ui` view drawn by core `Compose`, with optional
 * interactive `ChoiceAnswerContext` backed by `host.submitCardAnswer`).
 *
 * While the call runs, or when it failed, or when the package is disabled, the
 * caller's generic fallback renders so old transcripts remain readable.
 * A component card may start a long operation with `host.tasks.start(…,
 * callId, …)`; the host shows its progress and Cancel under the card.
 */
export function ExtensionChatCard(
  props: ExtensionChatCardInput & { toolName: string; fallback: JSX.Element }
) {
  const host = useOptionalExtensionHost();
  const taskKey = () =>
    props.sessionId === undefined
      ? props.callId
      : `${props.sessionId}/${props.callId}`;
  const row = () => {
    if (props.running || props.error != null) return undefined;
    return host?.chatCardFor(props.toolName);
  };
  return (
    <Show when={host && row()} fallback={props.fallback} keyed>
      {(found) =>
        host ? (
          <Switch fallback={props.fallback}>
            <Match when={found.contribution.render === 'component'}>
              <RenderedContribution<ChatCardProps>
                host={host}
                contributionKey={found.key}
                props={{
                  callId: props.callId,
                  taskKey: taskKey(),
                  result: props.output,
                  // The session the card is in: `ui.openBeside` opens beside it.
                  ...(props.sessionId !== undefined
                    ? {
                        target: {
                          type: 'agent-session',
                          id: props.sessionId,
                          title: '',
                        },
                      }
                    : {}),
                  ...(found.contribution.answerSchema !== undefined &&
                  props.sessionId !== undefined
                    ? {
                        submit: (answer: unknown) =>
                          host.submitCardAnswer(found.key, {
                            sessionId: props.sessionId!,
                            turn: props.turn ?? 0,
                            cardId: props.callId,
                            value: answer,
                          }),
                      }
                    : {}),
                }}
                fallback={props.fallback}
              />
              <TaskRunStatus
                host={host}
                packageId={found.packageId}
                runKey={taskKey()}
              />
            </Match>
            <Match
              when={
                found.contribution.render === 'view' &&
                viewCardData(props.output)
              }
            >
              {(card) => (
                <ExtensionViewCardBody
                  host={host}
                  packageId={found.packageId}
                  contributionKey={found.key}
                  hasAnswerSchema={
                    found.contribution.answerSchema !== undefined
                  }
                  sessionId={props.sessionId}
                  turn={props.turn ?? 0}
                  card={card()}
                  fallback={props.fallback}
                />
              )}
            </Match>
          </Switch>
        ) : (
          props.fallback
        )
      }
    </Show>
  );
}
