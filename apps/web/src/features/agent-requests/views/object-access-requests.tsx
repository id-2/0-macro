import { type TranslationKey, t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { getDisplayName, tryRoxId } from '@core/user';
import { fireAndForget } from '@core/util/fireAndForget';
import { isCurrentQueryAccount } from '@queries/auth/account-scope';
import { useQueryAccount } from '@queries/auth/use-query-account';
import { getBotDisplayName } from '@queries/messages/message-sender';
import { isAccessiblePreviewItem, useItemPreview } from '@queries/preview';
import { useQuery, useQueryClient } from '@tanstack/solid-query';
import { Button, Skeleton } from '@ui';
import {
  type Accessor,
  createMemo,
  createSignal,
  For,
  onCleanup,
  Show,
  Suspense,
} from 'solid-js';
import { shortTime } from '../components/short-time';
import type { RequestFailure } from '../context/agent-requests-context';
import {
  fragmentLabel,
  type ObjectAccessLevel,
  type ObjectAccessRequest,
  type ObjectKind,
} from '../core/object-access';
import {
  answerObjectAccessRequest,
  messageSubjectQueryOptions,
  objectAccessRequestsQueryOptions,
} from '../queries/object-access-requests';

const KIND = {
  email_message: 'agentObjectAccess.kindEmailMessage',
  document: 'agentObjectAccess.kindDocument',
} as const satisfies Record<ObjectKind, TranslationKey>;

const METADATA = {
  email_message: 'agentObjectAccess.levelReadMetadataEmail',
  document: 'agentObjectAccess.levelReadMetadataDocument',
} as const satisfies Record<ObjectKind, TranslationKey>;

const LEVEL = {
  discover: 'agentObjectAccess.levelDiscover',
  read_fragment: 'agentObjectAccess.levelReadFragment',
  read_content: 'agentObjectAccess.levelReadContent',
  modify: 'agentObjectAccess.levelModify',
} as const satisfies Record<
  Exclude<ObjectAccessLevel, 'read_metadata'>,
  TranslationKey
>;

type Viewer = NonNullable<ReturnType<ReturnType<typeof useQueryAccount>>>;

/**
 * Agents' open asks for access to the viewer's email and documents, each for
 * one task. Approving grants exactly what was asked for that task only.
 * Renders nothing while there are none.
 */
export function ObjectAccessRequests() {
  const account = useQueryAccount();
  const viewer = createMemo(() => account(), undefined, {
    equals: (previous, next) =>
      previous?.userId === next?.userId && previous?.session === next?.session,
  });
  return (
    <Show when={viewer()} keyed>
      {(current) => (
        <Suspense fallback={null}>
          <ViewerRequests viewer={current} />
        </Suspense>
      )}
    </Show>
  );
}

function ViewerRequests(props: { viewer: Viewer }) {
  const queryClient = useQueryClient();
  const scopeKey = () => `${props.viewer.userId}:${props.viewer.session}`;
  const requests = useQuery(() => objectAccessRequestsQueryOptions(scopeKey()));
  const left = new AbortController();
  onCleanup(() => left.abort());

  const answer = async (requestId: string, approve: boolean) => {
    const scope = {
      isCurrent: () => isCurrentQueryAccount(props.viewer),
      signal: left.signal,
    };
    const result = await answerObjectAccessRequest(
      queryClient,
      scopeKey(),
      scope,
      requestId,
      approve
    );
    if (result.isErr() && !left.signal.aborted)
      toast.failure(failureText(result.error));
  };

  return (
    <Show when={(requests.data?.length ?? 0) > 0}>
      <section
        aria-label={t('agentObjectAccess.title')}
        class="flex flex-col gap-2 rounded-xl bg-dialog p-5 touch:p-4"
      >
        <h2 class="text-base font-medium text-ink">
          {t('agentObjectAccess.title')}
        </h2>
        <p class="text-sm leading-relaxed text-ink/60">
          {t('agentObjectAccess.description')}
        </p>
        <ul class="flex flex-col gap-2">
          <For each={requests.data}>
            {(request) => (
              <Suspense
                fallback={
                  <Skeleton.Root label={t('common.loading')}>
                    <Skeleton.Box radius="xl" class="h-36 w-full" />
                  </Skeleton.Root>
                }
              >
                <Show
                  when={request.objectKind === 'email_message'}
                  fallback={
                    <DocumentRequest request={request} onAnswer={answer} />
                  }
                >
                  <EmailRequest
                    request={request}
                    scopeKey={scopeKey()}
                    onAnswer={answer}
                  />
                </Show>
              </Suspense>
            )}
          </For>
        </ul>
      </section>
    </Show>
  );
}

function failureText(failure: RequestFailure): string {
  return failure === 'conflict' || failure === 'gone'
    ? t('agentObjectAccess.settled')
    : t('agentObjectAccess.answerFailed');
}

type RequestProps = {
  request: ObjectAccessRequest;
  onAnswer: (requestId: string, approve: boolean) => Promise<void>;
};

function EmailRequest(props: RequestProps & { scopeKey: string }) {
  const subject = useQuery(() =>
    messageSubjectQueryOptions(props.scopeKey, props.request.objectId)
  );
  const name = () => {
    if (subject.isPending || subject.isError) return undefined;
    return subject.data?.trim() || t('agentObjectAccess.noSubject');
  };
  return (
    <RequestRow
      request={props.request}
      objectName={name()}
      onAnswer={props.onAnswer}
    />
  );
}

function DocumentRequest(props: RequestProps) {
  const name = useDocumentName(() => props.request.objectId);
  return (
    <RequestRow
      request={props.request}
      objectName={name()}
      onAnswer={props.onAnswer}
    />
  );
}

/** A document's (or task's) name, once the viewer is known to see it. */
function useDocumentName(id: Accessor<string>) {
  const [preview] = useItemPreview(() => ({ id: id(), type: 'document' }));
  return () => {
    const item = preview();
    if (!isAccessiblePreviewItem(item)) return undefined;
    return item.name.trim() || t('agentObjectAccess.untitled');
  };
}

/**
 * One request. It can be approved only once the viewer sees which object it
 * is about; it can always be denied.
 */
function RequestRow(props: RequestProps & { objectName: string | undefined }) {
  const [busy, setBusy] = createSignal(false);
  const taskName = useDocumentName(() => props.request.taskId);
  const agentName = () =>
    getBotDisplayName(props.request.agentId) ||
    getDisplayName(tryRoxId(props.request.agentId)) ||
    t('agentObjectAccess.unknownAgent');
  const what = () => {
    const { fragment, level, objectKind } = props.request;
    if (fragment) {
      const label = fragmentLabel(fragment);
      return t(`agentObjectAccess.${label.key}`, label.values);
    }
    return t(level === 'read_metadata' ? METADATA[objectKind] : LEVEL[level]);
  };
  const answer = async (approve: boolean) => {
    setBusy(true);
    await props.onAnswer(props.request.id, approve);
    setBusy(false);
  };

  return (
    <li class="flex flex-col gap-1 border-t border-ink/[0.06] pt-2 text-sm">
      <span class="font-medium text-ink">{agentName()}</span>
      <span class="break-words text-ink">
        {t(KIND[props.request.objectKind])}
        {': '}
        {props.objectName ?? t('agentObjectAccess.unknownObject')}
      </span>
      <span class="text-ink">
        {t('agentObjectAccess.wants', { what: what() })}
      </span>
      <blockquote class="break-words text-ink-muted">
        “{props.request.reason}”
      </blockquote>
      <span class="break-words text-xs text-ink-muted">
        {t('agentObjectAccess.forTask', {
          task: taskName() ?? t('agentObjectAccess.unknownTask'),
        })}
        {' · '}
        {t('agentObjectAccess.expires', {
          time: shortTime(props.request.expiresAt),
        })}
      </span>
      <Show when={props.request.externalModel}>
        <span class="text-xs text-ink-muted">
          {t('agentObjectAccess.externalModel')}
        </span>
      </Show>
      <div class="flex gap-2">
        <Button
          variant="primary"
          size="sm"
          disabled={busy() || props.objectName === undefined}
          onClick={() =>
            fireAndForget(answer(true), 'agent-object-access-approve')
          }
        >
          {t('agentObjectAccess.approve')}
        </Button>
        <Button
          variant="ghost"
          size="sm"
          disabled={busy()}
          onClick={() =>
            fireAndForget(answer(false), 'agent-object-access-deny')
          }
        >
          {t('agentObjectAccess.deny')}
        </Button>
      </div>
    </li>
  );
}
