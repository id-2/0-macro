/**
 * Routes a folded tool call to its detail component — the chat block's
 * `RenderTool`/handler-map analog (`tool/handler.tsx`).
 *
 * The fold has already decided what every call is: a coding-harness tool by
 * kind (terminal, edit, read, ...), a Rox tool by name, a user tool the
 * user finishes, or a delegated subagent. Generic calls explicitly addressed
 * to Rox's MCP server may also use a registered renderer, after that renderer
 * validates the payload. External servers never select Rox UI by name alone.
 */

<<<<<<< HEAD
import { ExtensionChatCard } from '@app/lib/extension-host/views/extension-chat-card';
import {
  ExclusiveSlot,
  toolResultQualifier,
} from '@app/lib/extension-host/views/extension-slot';
||||||| 969dd62ca1
=======
import {
  isChangePermissions,
  isShowPermissions,
  parseChangePermissions,
  parseShowPermissions,
} from '@app/features/agent-permissions/queries/wire';
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
import { hasToolRenderer } from '@core/component/AI/component/tool/handler';
import { type JSX, Match, Show, Switch } from 'solid-js';
import { isCodeModeSupportCall } from '../../state/code-mode-support';
import {
  isCodeExecution,
  presentedReviewId,
  rendersOwnView,
} from '../../state/tool-groups';
import { settledToolStatus } from '../../ui';
import { CodeExecutionPart } from '../../views/CodeExecutionPart';
import {
  ChangePermissionsPart,
  ShowPermissionsPart,
} from '../../views/PermissionToolParts';
import { PresentedReviewPart } from '../../views/PresentedReviewPart';
import { DisplayResultsToolCall } from './DisplayResultsToolCall';
import { EditToolCall } from './EditToolCall';
import { ExchangeToolCall } from './ExchangeToolCall';
import { OutputToolCall } from './OutputToolCall';
import { PathsToolCall } from './PathsToolCall';
import { RoxToolCall } from './RoxToolCall';
import { SearchToolCall } from './SearchToolCall';
import { SubagentToolCall } from './SubagentToolCall';
import {
  type ToolCallCommon,
  type ToolCallContext,
  type ToolUsePart,
  toolLabel,
} from './shared';
import { TerminalToolCall } from './TerminalToolCall';
import { UserToolCall } from './UserToolCall';

/** Extracts an extension tool name from Rox's own MCP server or native toolset only. */
function extensionToolName(name: ToolUsePart['name']): string {
  if (name.kind === 'mcp' && name.server === 'macro') return name.tool;
  if (name.kind === 'native' && name.name.startsWith('ext__')) return name.name;
  return '';
}

/** The tool name a `tool-result-view` holder is keyed by. */
function resultViewToolName(name: ToolUsePart['name']): string {
  if (name.kind === 'mcp') return name.tool;
  if (name.kind === 'native') return name.name;
  return '';
}

/** Reads the turn number encoded in `ToolCallContext.messageId` (`<session>:<turn>:...`). */
function turnFromMessageId(messageId: string): number {
  const segment = messageId.split(':')[1] ?? '';
  const parsed = Number.parseInt(segment, 10);
  return Number.isFinite(parsed) && parsed >= 0 ? parsed : 0;
}

export function ToolCallPart(props: {
  part: ToolUsePart;
  /** Where the part sits, for the chat components Rox tools render with. */
  context: ToolCallContext;
}): JSX.Element {
  const failed = () => props.part.status === 'failed';
  // A call the log still has running once its turn is over is not running
  // (see `settledToolStatus`).
  const status = () =>
    settledToolStatus(props.part.status, props.context.inFlight);
  // A failed call's row looks like any other; the agent explains what went
  // wrong in its reply.
  const stopped = () =>
    (props.part.status === 'pending' || props.part.status === 'running') &&
    status() === 'completed';
  const common = (): ToolCallCommon => ({
    id: props.part.id,
    label: toolLabel(props.part.name),
    status: status(),
    unsuccessful: failed(),
    stopped: stopped(),
    trailing: stopped() ? 'Stopped' : undefined,
  });

  // Non-keyed matches preserve the disclosure when a streamed update replaces
  // its detail object; each child receives the current detail through an accessor.
  return (
    <Switch>
      <Match when={isCodeModeSupportCall(props.part)}>{null}</Match>
      <Match when={presentedReviewId(props.part)}>
        {(id) => (
          <PresentedReviewPart
            sessionId={props.context.sessionId}
            reviewId={id()}
          />
        )}
      </Match>
      <Match
        when={isShowPermissions(props.part) && parseShowPermissions(props.part)}
      >
        {(result) => <ShowPermissionsPart result={result()} />}
      </Match>
      <Match
        when={
          isChangePermissions(props.part) && parseChangePermissions(props.part)
        }
      >
        {(result) => <ChangePermissionsPart result={result()} />}
      </Match>
      <Match when={isCodeExecution(props.part)}>
        <CodeExecutionPart
          part={props.part}
          common={common()}
          context={props.context}
        />
      </Match>
      <Match when={props.part.detail.kind === 'view' && props.part.detail}>
        {(detail) => (
          <DisplayResultsToolCall
            view={detail().view ?? undefined}
            error={detail().error}
            common={common()}
          />
        )}
      </Match>
      <Match when={props.part.detail.kind === 'terminal' && props.part.detail}>
        {(detail) => <TerminalToolCall detail={detail()} common={common()} />}
      </Match>
      <Match when={props.part.detail.kind === 'edit' && props.part.detail}>
        {(detail) => <EditToolCall detail={detail()} common={common()} />}
      </Match>
      <Match
        when={
          (props.part.detail.kind === 'read' ||
            props.part.detail.kind === 'delete' ||
            props.part.detail.kind === 'move') &&
          props.part.detail
        }
      >
        {(detail) => <PathsToolCall detail={detail()} common={common()} />}
      </Match>
      <Match when={props.part.detail.kind === 'search' && props.part.detail}>
        {(detail) => <SearchToolCall detail={detail()} common={common()} />}
      </Match>
      <Match
        when={
          (props.part.detail.kind === 'fetch' ||
            props.part.detail.kind === 'think') &&
          props.part.detail
        }
      >
        {(detail) => <OutputToolCall detail={detail()} common={common()} />}
      </Match>
      <Match when={props.part.detail.kind === 'other' && props.part.detail}>
        {(detail) => (
          <Show
            when={
              props.part.name.kind === 'mcp' &&
              props.part.name.server === 'macro' &&
              hasToolRenderer(props.part.name.tool)
            }
            fallback={
              // Extension tools (`ext__<package>__<tool>`, served by Rox's
              // own server) may have a package chat card; otherwise, and
              // after disable, the generic exchange renders.
              <ExtensionChatCard
                callId={props.part.id}
                sessionId={props.context.sessionId}
                turn={turnFromMessageId(props.context.messageId)}
                toolName={extensionToolName(props.part.name)}
                input={detail().input}
                output={detail().result ?? detail().output}
                error={detail().error}
                running={status() === 'running'}
                fallback={
                  // A package may hold the view of this tool's result; Rox
                  // tools, user tools (consent) and Passwords never reach
                  // here, so it replaces only the generic exchange.
                  <Show
                    when={toolResultQualifier(
                      resultViewToolName(props.part.name)
                    )}
                    fallback={
                      <ExchangeToolCall detail={detail()} common={common()} />
                    }
                  >
                    {(qualifier) => (
                      <ExclusiveSlot
                        slot="tool-result-view"
                        qualifier={qualifier()}
                        props={{
                          sessionId: props.context.sessionId,
                          callId: props.part.id,
                          toolName: qualifier(),
                          input: detail().input,
                          output: detail().result ?? detail().output,
                          error: detail().error ?? undefined,
                        }}
                        builtin={() => (
                          <ExchangeToolCall
                            detail={detail()}
                            common={common()}
                          />
                        )}
                      />
                    )}
                  </Show>
                }
              />
            }
          >
            <RoxToolCall
              detail={{
                kind: 'macro',
                input: detail().input,
                output: detail().result ?? detail().output,
                error: detail().error,
              }}
              common={common()}
              grouped={!rendersOwnView(props.part)}
              context={props.context}
            />
          </Show>
        )}
      </Match>
      <Match when={props.part.detail.kind === 'macro' && props.part.detail}>
        {(detail) => (
          <RoxToolCall
            detail={detail()}
            common={common()}
            grouped={!rendersOwnView(props.part)}
            context={props.context}
          />
        )}
      </Match>
      <Match when={props.part.detail.kind === 'user_tool' && props.part.detail}>
        {(detail) => (
          <UserToolCall
            detail={detail()}
            common={common()}
            inFlight={props.context.inFlight}
          />
        )}
      </Match>
      <Match when={props.part.detail.kind === 'subagent' && props.part.detail}>
        {(detail) => (
          <SubagentToolCall
            detail={detail()}
            common={common()}
            context={props.context}
          />
        )}
      </Match>
    </Switch>
  );
}
