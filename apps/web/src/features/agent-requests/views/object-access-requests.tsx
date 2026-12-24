import { type TranslationKey, t } from '@app/lib/i18n';
import { useUserId } from '@core/context/user';
import { Button } from '@ui';
import { For, Show } from 'solid-js';
import {
  fragmentLabel,
  type ObjectAccessLevel,
  type ObjectAccessRequest,
  type ObjectKind,
} from '../core/object-access';

const KIND = {
  email_message: 'agentObjectAccess.kindEmailMessage',
  document: 'agentObjectAccess.kindDocument',
} as const satisfies Record<ObjectKind, TranslationKey>;

const LEVEL = {
  discover: 'agentObjectAccess.levelDiscover',
  read_metadata: 'agentObjectAccess.levelReadMetadata',
  read_fragment: 'agentObjectAccess.levelReadFragment',
  read_content: 'agentObjectAccess.levelReadContent',
  modify: 'agentObjectAccess.levelModify',
} as const satisfies Record<ObjectAccessLevel, TranslationKey>;

import {
  useAnswerObjectAccessRequest,
  useObjectAccessRequests,
} from '../queries/object-access-requests';

/**
 * Agents' open asks for access to the viewer's email and documents, each for
 * one task. Approving grants exactly what was asked for that task only.
 * Renders nothing while there are none.
 */
export function ObjectAccessRequests() {
  const userId = useUserId();
  const viewer = () => userId() ?? '';
  const requests = useObjectAccessRequests(viewer);
  const answer = useAnswerObjectAccessRequest(viewer);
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
              <RequestRow
                request={request}
                busy={answer.isPending}
                onAnswer={(approve) =>
                  answer.mutate({ id: request.id, approve })
                }
              />
            )}
          </For>
        </ul>
      </section>
    </Show>
  );
}

function RequestRow(props: {
  request: ObjectAccessRequest;
  busy: boolean;
  onAnswer: (approve: boolean) => void;
}) {
  const what = () => {
    const fragment = props.request.fragment;
    if (!fragment) return t(LEVEL[props.request.level]);
    const label = fragmentLabel(fragment);
    return t(`agentObjectAccess.${label.key}`, label.values);
  };
  return (
    <li class="flex flex-col gap-1 border-t border-ink/[0.06] pt-2 text-sm">
      <span class="text-ink">
        {t(KIND[props.request.objectKind])}
        {' · '}
        {what()}
      </span>
      <blockquote class="text-ink-muted">“{props.request.reason}”</blockquote>
      <Show when={props.request.externalModel}>
        <span class="text-xs text-ink-muted">
          {t('agentObjectAccess.externalModel')}
        </span>
      </Show>
      <div class="flex gap-2">
        <Button
          variant="primary"
          size="sm"
          disabled={props.busy}
          onClick={() => props.onAnswer(true)}
        >
          {t('agentObjectAccess.approve')}
        </Button>
        <Button
          variant="ghost"
          size="sm"
          disabled={props.busy}
          onClick={() => props.onAnswer(false)}
        >
          {t('agentObjectAccess.deny')}
        </Button>
      </div>
    </li>
  );
}
