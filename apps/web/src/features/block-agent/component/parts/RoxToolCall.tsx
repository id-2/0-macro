/**
 * A Macro tool the fold recognized by name — reached over Macro's MCP
 * server, or called natively by Macro's own agent.
 *
 * Successful calls reuse their registered result renderer and its disclosure.
 * Running, failed, and stopped calls reuse the same renderer without a result,
 * so they keep the tool's own label and icon: a running row shimmers, a failed
 * one offers the tool's reason, and a stopped one says so.
 * Calls whose arguments do not fit the tool, or that have no renderer, keep a
 * summary-only row.
 * Only registered result renderers supply disclosures; raw payloads stay hidden.
 */

import { t } from '@app/lib/i18n';
import {
  hasToolRenderer,
  RenderTool,
} from '@core/component/AI/component/tool/handler';
import { parseLegacyGeneratedImage } from '@core/component/AI/component/tool/legacy-generated-image';
import type { ToolDetail } from '@service-agent-fold/generated/types';
import {
  deserializeToolCall,
  deserializeToolResponse,
  type NamedTool,
  type ToolName,
} from '@service-cognition/generated/tools/tool';
import { createMemo, ErrorBoundary, type JSX, Show, Suspense } from 'solid-js';
import { match } from 'ts-pattern';
import { isToolActive, ToolCard } from '../../ui';
import type { ToolCallCommon, ToolCallContext } from './shared';

type RoxDetail = Extract<ToolDetail, { kind: 'macro' }>;
type ToolResponse = NamedTool<ToolName, 'response'>;

export function RoxToolCall(props: {
  detail: RoxDetail;
  common: ToolCallCommon;
  grouped?: boolean;
  context: ToolCallContext;
}): JSX.Element {
  const response = createMemo(() =>
    deserializeToolResponse({
      id: props.common.id,
      name: props.common.label,
      json: props.detail.output,
    }).unwrapOr(undefined)
  );
  const legacyImage = createMemo(() =>
    parseLegacyGeneratedImage(props.common.label, props.detail.output)
  );
  const call = createMemo(() =>
    deserializeToolCall({
      id: props.common.id,
      name: props.common.label,
      json: props.detail.input,
    }).unwrapOr(undefined)
  );
  // The renderer parses its arguments once; a running call's can still be
  // replaced (a harness may send `{}` before the real input), so it remounts
  // when their content changes.
  const inputKey = createMemo(() => JSON.stringify(props.detail.input));
  const subtitle = () => {
    const input = call()?.data;
    if (input && 'query' in input && typeof input.query === 'string') {
      return input.query;
    }
    if (input && 'url' in input && typeof input.url === 'string') {
      return input.url;
    }
    if (
      (props.common.label === 'SearchSkills' ||
        props.common.label === 'NameSearch') &&
      input &&
      'name' in input &&
      typeof input.name === 'string'
    ) {
      return input.name;
    }
    return undefined;
  };
  const error = () => props.detail.error ?? responseError(response());
  const failure = () => props.common.status === 'failed' || error() != null;
  const running = () => isToolActive(props.common.status);
  // Until a delegation's arguments parse, its row still says what it is
  // starting, the way it will once they do.
  const streamingTitle = () => {
    if (!running()) return undefined;
    return match(props.common.label)
      .with(
        'Delegate',
        () =>
          extractPartialTitle(props.detail.input) ??
          t('agentSession.startingSubagent')
      )
      .with('StopRun', () => t('agentSession.stoppingSubagent'))
      .with('MessageRun', () => t('agentSession.messagingSubagent'))
      .otherwise(() => undefined);
  };

  const fallback = () => (
    <ToolCard
      title={streamingTitle() ?? props.common.label}
      subtitle={subtitle()}
      status={props.common.status}
      trailing={
        props.common.trailing ??
        (!failure() && props.common.status === 'completed'
          ? resultSummary(response())
          : undefined)
      }
    />
  );
  const canRenderResults = () =>
    props.common.status === 'completed' &&
    !props.common.unsuccessful &&
    props.common.trailing == null &&
    !failure() &&
    (response() !== undefined || legacyImage() !== undefined);
  const canRenderFailure = () =>
    (props.common.status === 'completed' || props.common.status === 'failed') &&
    failure();
  const showsResult = () => !running() && !props.common.stopped && !failure();

  return (
    <Show
      when={
        (canRenderResults() ||
          canRenderFailure() ||
          running() ||
          props.common.stopped) &&
        call() !== undefined &&
        hasToolRenderer(props.common.label)
      }
      fallback={fallback()}
    >
      <Show when={inputKey()} keyed>
        <ErrorBoundary fallback={fallback()}>
          <Suspense fallback={fallback()}>
            <RenderTool
              tool_id={props.common.id}
              name={props.common.label}
              json={props.detail.input}
              response={
                showsResult()
                  ? { json: props.detail.output, name: props.common.label }
                  : undefined
              }
              error={failure() ? error() : undefined}
              stopped={props.common.stopped}
              chat_id={props.context.sessionId}
              message_id={props.context.messageId}
              part_index={props.context.partIndex}
              isComplete={!running()}
              renderContext={{
                renderContext: {
                  isStreaming: running(),
                  grouped: props.grouped ?? true,
                  followedBy: props.context.followedBy,
                },
              }}
            />
          </Suspense>
        </ErrorBoundary>
      </Show>
    </Show>
  );
}

/** Counts come from schema-validated results, never prose or input guesses. */
function resultSummary(response: ToolResponse | undefined): string | undefined {
  if (!response) return undefined;
  const data = response.data;
  if (typeof data !== 'object' || data === null) return undefined;
  if ('results' in data && Array.isArray(data.results)) {
    const additional =
      'additional_matches' in data && Array.isArray(data.additional_matches)
        ? data.additional_matches.length
        : 0;
    const count = data.results.length + additional;
    return t('agentSession.resultCount', { count });
  }
  if ('items' in data && Array.isArray(data.items)) {
    return t('agentSession.items', { count: data.items.length });
  }
  return undefined;
}

function responseError(response: ToolResponse | undefined): string | undefined {
  if (!response) return undefined;
  const data = response.data;
  if (typeof data !== 'object' || data === null) return undefined;
  if ('success' in data && data.success === false) {
    return 'message' in data && typeof data.message === 'string'
      ? data.message || t('agentSession.toolFailed')
      : t('agentSession.toolFailed');
  }
  return undefined;
}

/** Pull a partial `title` out of streaming `Delegate` arguments before full schema parse succeeds. */
function extractPartialTitle(input: unknown): string | undefined {
  if (input && typeof input === 'object' && 'title' in input) {
    const raw = (input as { title?: unknown }).title;
    if (typeof raw === 'string') {
      const cleaned = raw.replace(/\s+/g, ' ').trim();
      if (cleaned.length > 0) return cleaned.slice(0, 48);
    }
  }
  if (typeof input === 'string') {
    const match = /"title"\s*:\s*"([^"\\]{2,48})/.exec(input);
    if (match?.[1]) {
      const cleaned = match[1].replace(/\s+/g, ' ').trim();
      if (cleaned.length > 0) return cleaned;
    }
  }
  return undefined;
}
