import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import { Key } from '@solid-primitives/keyed';
import { createSignal, onCleanup } from 'solid-js';
import type { ActivitySource, Outcome } from '../context/bot-profile-context';
import type { ActionRequest, WorkSession } from '../core/activity';
import { createChange } from '../primitives/lifecycle';
import { RequestCard } from './request-card';

const CLOCK_MS = 30_000;

function answerFailure(outcome: Extract<Outcome, { ok: false }>): string {
  if (outcome.status === 410) return t('botProfile.requestExpired');
  if (outcome.status === 409) return t('botProfile.requestAnswered');
  return t('botProfile.requestFailed');
}

/** A card for each thing the bot asks its owner to approve. */
export function RequestList(props: {
  requests: readonly ActionRequest[];
  answer: ActivitySource['answer'];
  /** The work that waits for the answer, where it is listed. */
  workOf?(sessionId: string): WorkSession | undefined;
  /** Absent where that work is on screen already. */
  onOpenWork?(sessionId: string): void;
}) {
  const answering = createChange();
  const [now, setNow] = createSignal(Date.now());
  const clock = setInterval(() => setNow(Date.now()), CLOCK_MS);
  onCleanup(() => clearInterval(clock));

  const answer = async (requestId: string, choice: 'approve' | 'deny') => {
    const outcome = await answering.run(() => props.answer(requestId, choice));
    if (outcome && !outcome.ok) toast.failure(answerFailure(outcome));
  };

  return (
    <Key each={props.requests} by="id">
      {(request) => (
        <RequestCard
          request={request()}
          work={props.workOf?.(request().sessionId)}
          now={now()}
          answering={answering.pending()}
          onApprove={() =>
            fireAndForget(answer(request().id, 'approve'), 'bot-profile')
          }
          onDeny={() =>
            fireAndForget(answer(request().id, 'deny'), 'bot-profile')
          }
          onOpenWork={
            props.onOpenWork && (() => props.onOpenWork?.(request().sessionId))
          }
        />
      )}
    </Key>
  );
}
